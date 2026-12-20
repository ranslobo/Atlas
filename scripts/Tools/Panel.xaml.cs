using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using Microsoft.Win32;
namespace Atlas;
public partial class ToolsWindow : Window
{
    readonly Profile profile;
    readonly Dictionary<string,Button> tabs=[];
    readonly Dictionary<Rule,Watch> watchers=[];
    readonly Search search=new();
    Keys keys=null!;
    CancellationTokenSource? scan;
    string page="";
    bool busy;
    string folder=Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
    static SolidColorBrush ColorOf(string c)=>new((Color)ColorConverter.ConvertFromString(c));
    static TextBlock Label(string text,int size=14,string color="#253853",bool bold=false)=>new() {
        Text=text,TextWrapping=TextWrapping.Wrap,FontSize=size,Foreground=ColorOf(color),
        FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal,Margin=new(0,3,8,3),VerticalAlignment=VerticalAlignment.Center
    };
    static TextBox Field(string text,int width)=>new(){Text=text,Width=width};
    static WrapPanel Line(params UIElement[] items) {
        var panel=new WrapPanel();
        foreach(var item in items) panel.Children.Add(item);
        return panel;
    }
    static Border Card(params UIElement[] items) {
        var p=new StackPanel();
        foreach(var item in items) p.Children.Add(item);
        return new Border { Child=p, CornerRadius=new(10), Padding=new(16,12,14,12),Margin=new(0,0,0,10),
            Background=Brushes.White,BorderThickness=new(1),BorderBrush=ColorOf("#DFE4ED") };
    }
    void Say(string text) {
        if(!Dispatcher.CheckAccess()) { Dispatcher.InvokeAsync(()=>Say(text)); return; }
        Status.Text=text;
        Status.ToolTip=text;
    }
    Button Btn(string name,Action run,string? color=null) {
        var b=new Button {Content=name};
        if(color!=null) { b.Background=ColorOf(color); b.Foreground=Brushes.White; }
        b.Click+=(_,_)=>{ try { run(); } catch(Exception e) { Say(e.Message); } };
        return b;
    }
    const string Primary="#165FCA", Danger="#AA2843";
    async void Work(Func<Task> run) {
        if(busy) return;
        busy=true;
        Nav.IsEnabled=false;
        try { await run(); }
        catch(OperationCanceledException) { Say("Cancelled."); }
        catch(Exception e) { Say(e.Message); }
        finally { busy=false; Nav.IsEnabled=true; }
    }
    bool Confirm(string message)=>MessageBox.Show(this,message,"Atlas Tools",MessageBoxButton.YesNo,MessageBoxImage.Warning,MessageBoxResult.No)==MessageBoxResult.Yes;
    static void Browse(TextBox field) {
        var dialog=new OpenFolderDialog();
        if(dialog.ShowDialog()==true) field.Text=dialog.FolderName;
    }
    void Group(string title)=>Nav.Children.Add(new TextBlock {Text=title,FontSize=11,FontWeight=FontWeights.Bold,Foreground=ColorOf("#9BAFCB"),Margin=new(16,15,0,6)});
    void Tab(string title,string icon) {
        var button=Btn(title,()=>Select(title));
        button.Content=Line(new TextBlock { Text=icon, FontFamily=new("Segoe MDL2 Assets"),Margin=new(0,3,12,0),FontSize=16 },new TextBlock{Text=title});
        button.HorizontalContentAlignment=HorizontalAlignment.Left;
        button.Margin=new(0,1,8,1);
        tabs.Add(title,button);
        Nav.Children.Add(button);
    }
    readonly bool machine;
    Button Advanced()=>Btn("Manage all users…",()=>{
        if(Confirm("Open a separate administrator window for device policies and removal across accounts? No changes until you confirm a selection."))
            Process.Start(new ProcessStartInfo(Environment.ProcessPath!) {UseShellExecute=true,Verb="runas",Arguments="maintenance"});
    });
    internal ToolsWindow(Profile settings,bool admin=false) {
        machine=admin;
        profile=settings;
        InitializeComponent();
        if(machine) {
            Title="Atlas Tools · Administrator";
            Foot.Text="Device-wide settings · Administrator";
            Group("ALL USERS");
            Tab("Debloat","\uE713"); Tab("Purge","\uE74D");
            Select("Debloat");
            return;
        }
        Group("WORKSPACE");
        Tab("Content search","\uE721"); Tab("Automations","\uE768"); Tab("Shortcuts","\uE765");
        Group("WINDOWS");
        Tab("Event viewer","\uE9D9"); Tab("Disks","\uEDA2"); Tab("Devices","\uE772");
        Group("MAINTENANCE");
        Tab("Debloat","\uE713"); Tab("Purge","\uE74D");
        SourceInitialized+=(_,_)=>{
            var h=new WindowInteropHelper(this).Handle;
            keys=new(h,Say,Launch,()=>{ Restore(); Select("Shortcuts"); });
            HwndSource.FromHwnd(h).AddHook(keys.Hook);
            foreach(var key in profile.Keys) try { keys.Bind(key); } catch(Exception e) { Say(e.Message); }
            foreach(var rule in profile.Rules.Where(r=>r.Enabled)) try { StartWatch(rule); } catch(Exception e) { Say(e.Message); }
        };
        Closing+=(_,e)=>{ if(busy) { scan?.Cancel(); e.Cancel=true; Say("Wait for the current operation to finish."); } };
        Closed+=(_,_)=>{ foreach(var w in watchers.Values) w.Dispose(); };
        Select("Content search");
    }
    internal void Restore() { if(WindowState==WindowState.Minimized) WindowState=WindowState.Normal; Activate(); }
    void Launch(string action) {
        if(action is "Atlas" or "Argus") {
            var root=Path.GetDirectoryName(Path.TrimEndingDirectorySeparator(AppContext.BaseDirectory))!;
            if(action=="Atlas") Process.Start(Path.Combine(root,"Atlas.exe"));
            else Process.Start(new ProcessStartInfo(Path.Combine(root,@"Argus\Argus.exe")) {
                WorkingDirectory=Path.Combine(root,"Argus"),ArgumentList={"--identifier","io.atlas.argus","--page","processes"} });
        } else if(!busy && tabs.ContainsKey(action)) { Restore(); Select(action); }
    }
    internal void Select(string title) {
        if(busy || !tabs.ContainsKey(title)) return;
        page=title;
        foreach(var (id,b) in tabs) {
            b.Foreground=ColorOf(id==page?"#7DEAD6":"#E3EAF6");
            b.Background=ColorOf(id==page?"#28445A":"#162237");
        }
        Body.Children.Clear(); Scroll.ScrollToTop();
        TitleText.Text=title;
        Say("Ready");
        switch(title) {
            case "Content search": SearchPage(); break;
            case "Automations": RulesPage(); break;
            case "Shortcuts": KeysPage(); break;
            case "Debloat": Debloat(); break;
            case "Purge": Inspect("purge"); break;
            case "Event viewer": Inspect("events"); break;
            case "Disks": Inspect("disks"); break;
            case "Devices": Inspect("devices"); break;
        }
    }
    void SearchPage() {
        Description.Text="Find text inside PDF, Word, Excel, PowerPoint, source code and plain text files.";
        var root=Field(folder,435); var query=Field("",330); var filter=Field("*",95);
        var results=new StackPanel();

        void Run()=>Work(async ()=>{
            if(string.IsNullOrWhiteSpace(root.Text) || string.IsNullOrWhiteSpace(filter.Text)) throw new ArgumentException("Choose a folder and filename pattern.");
            folder=Path.GetFullPath(root.Text);
            var q=query.Text; var glob=filter.Text;
            var location=folder;
            results.Children.Clear();
            using var cts=new CancellationTokenSource();
            scan=cts;
            Say("Reading files…");
            try {
                var found=await Task.Run(()=>search.Run(location,q,cts.Token,glob));
                Say($"{found.Matches.Count} matches   /   {found.Scanned} files read   /   {found.Skipped} skipped"+(found.Truncated?"   /   Partial results · narrow the folder":""));
                foreach(var hit in found.Matches) {
                    var path=Path.Combine(location,hit.File);
                    results.Children.Add(Card(Label(hit.File,15,Primary,true),Label(hit.Match),Line(Btn("Show in Atlas",()=>Process.Start(new ProcessStartInfo(
                        Path.GetFullPath(Path.Combine(AppContext.BaseDirectory,"..","Atlas.exe"))) { ArgumentList={Path.GetDirectoryName(path)!} })),
                        Btn("Copy path",()=>Clipboard.SetText(path)))));
                }
                if(found.Matches.Count==0) results.Children.Add(Card(Label("No matching text in the files read.")));
            } finally { scan=null; }
        });
        var start=Btn("Search",Run,Primary);
        query.KeyDown+=(_,e)=>{if(e.Key==Key.Enter) Run();};
        Body.Children.Add(Card(Label("Search folder",14,"#384D68",true),Line(root,Btn("Browse…",()=>Browse(root))),
            Label("Text and filename filter",14,"#384D68",true),Line(query,filter,start,Btn("Stop",()=>scan?.Cancel()))));
        Body.Children.Add(Label("Example: Crestron   ·   *.pdf      /      Use * for all supported types.",13,"#586883"));
        Body.Children.Add(results);
    }
    void Debloat() {
        Description.Text="Disable suggestions and personalization for this Windows account. Atlas saves each original setting before changing it.";
        if(machine) Description.Text="Device policies for all users. Review existing values first. Managed devices may override changes.";
        var options=(machine?Tweak.Policies:Tweak.Options).Select(t=>(t,box:new CheckBox{Content=t.Name+"   ·   "+(t.Saved?"Backup saved":t.Read()==t.Value?"Off":t.Read() is int val?"Current: "+val:"Default")})).ToArray();
        void Apply(bool undo) {
            var selected=options.Where(x=>x.box.IsChecked==true && (!undo||x.t.Saved)).Select(x=>x.t).ToArray();
            if(selected.Length==0) { Say("Select applicable settings first."); return; }
            if(machine && !Confirm("This affects ALL accounts. Continue to review the selected policies?")) return;
            if(!Confirm((undo?"Restore saved values?":"Disable these settings?")+"\n\n"+string.Join("\n",selected.Select(t=>t.Name)))) return;
            var errors=new List<string>();
            foreach(var t in selected) try { t.Change(undo); } catch(Exception e) { errors.Add(e.Message); }
            Select(page);
            Say(errors.Count==0?"Done. Some changes take effect after signing out.":string.Join("; ",errors));
        }
        Body.Children.Add(Line(Btn("Select all",()=>{foreach(var x in options)x.box.IsChecked=true;}),
            Btn("Clear",()=>{foreach(var x in options)x.box.IsChecked=false;}),
            Btn("Disable selected",()=>Apply(false),Primary),Btn("Restore selected",()=>Apply(true))));
        Body.Children.Add(Card(options.Select(x=>(UIElement)x.box).ToArray()));
        if(!machine) Body.Children.Add(Line(Advanced()));
        Say(machine?"All users   /   Windows edition and policy support vary.":"Current user only  /  Windows policies may override these preferences.");
    }
    void Inspect(string view) {
        bool purge=view=="purge";
        Description.Text=view switch {
            "events"=>"Recent errors, warnings and critical events from System and Application.",
            "devices"=>"Connected devices, driver status and hardware IDs.",
            "disks"=>"Physical disks, partition styles, volume health and available space.",
            _=>"Remove selected optional apps from your Windows account. Local app data may be lost. No automatic undo."
        };
        if(machine) Description.Text="All users removes existing installations. New profiles removes provisioning from the Windows image. Each is separate and cannot be undone here.";
        var area=new StackPanel();
        var filter=Field("",245);
        var items=new List<(Row row,CheckBox box,Border card)>();
        void Filter() {
            foreach(var x in items) x.card.Visibility=x.row.ToString().Contains(filter.Text,StringComparison.OrdinalIgnoreCase)?Visibility.Visible:Visibility.Collapsed;
        }
        async Task Load() {
            area.Children.Clear(); items.Clear(); Say("Reading Windows…");
            var rows=await Task.Run(()=>Windows.View(view,machine));
            foreach(var row in rows) {
                var check=new CheckBox{Content=row.Name,FontWeight=FontWeights.SemiBold};
                var card=Card(purge?check:Label(row.Name,15,"#243655",true),Label(row.State,13,Primary,true),Label(row.Detail,13,"#50617B"));
                items.Add((row,check,card)); area.Children.Add(card);
            }
            Filter(); Say($"{rows.Length} "+(purge?"optional apps found. Nothing is selected by default.":"entries"));
        }
        void Remove() {
            if(busy) return;
            var list=items.Where(x=>x.box.IsChecked==true).Select(x=>x.row).ToArray();
            if(list.Length==0) { Say("Select apps to remove."); return; }
            string warning=machine?"Remove the listed packages for ALL users or future profiles as marked? No undo.":"Uninstall for this account?";
            if(!Confirm(warning+" App data can be permanently lost.\n\n"+string.Join("\n",list.Select(r=>r.Name+" · "+r.State)))) return;
            Work(async ()=>{
                var errors=new List<string>();
                foreach(var row in list) {
                    Say("Removing "+row.Name);
                    try { await Task.Run(()=>Windows.Remove(row,machine)); } catch(Exception e) { errors.Add(row.Name+": "+e.Message); }
                }
                await Load();
                Say($"Removed {list.Length-errors.Count} of {list.Length}. "+string.Join("; ",errors));
            });
        }
        filter.TextChanged+=(_,_)=>Filter();
        Body.Children.Add(Line(Label("Filter"),filter,Btn("Refresh",()=>Work(Load)),
            purge?Btn("Review removal",Remove,Danger):Btn("Open Windows console",()=>Windows.Manage(view),Primary)));
        if(purge && !machine) Body.Children.Add(Line(Advanced()));
        Body.Children.Add(area);
        Work(Load);
    }
}
