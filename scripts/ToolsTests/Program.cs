using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Text.Json;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media.Imaging;
using System.Windows.Media;
using Atlas;
using UglyToad.PdfPig.Writer;
using UglyToad.PdfPig.Fonts.Standard14Fonts;
using UglyToad.PdfPig.Core;
class Program
{
    static void Check(bool result,string message) { if(!result) throw new Exception(message); }
    static IEnumerable<T> Controls<T>(DependencyObject root) where T:DependencyObject {
        if(root is T t) yield return t;
        foreach(var child in LogicalTreeHelper.GetChildren(root).OfType<DependencyObject>())
            foreach(var item in Controls<T>(child)) yield return item;
    }
    static void Press(DependencyObject root,string label) =>
        Controls<Button>(root).Single(b=>b.Content.ToString()==label).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
    [STAThread]
    static void Main(string[] args) {
        var root=Directory.CreateTempSubdirectory("atlas-test-").FullName;
        Console.WriteLine(root);
        var a=Directory.CreateDirectory(Path.Combine(root,"source")).FullName;
        var b=Directory.CreateDirectory(Path.Combine(root,"result")).FullName;
        var rule=new Rule(a,b,"*Invoice*.txt",false).Check([]);
        var done=new ManualResetEventSlim();
        var path=Path.Combine(a,"Invoice.txt");
        var dest=Path.Combine(b,"Invoice.txt");
        using(var watch=new Watch(rule,msg=>done.Set())) {
            watch.Start();
            File.WriteAllText(path,"Atlas Sample");
            Check(done.Wait(8000)&&File.Exists(dest)&&File.Exists(path),"copy");
        }
        File.WriteAllText(path,"Changed");
        try { rule.Apply(path); throw new Exception("overwrite"); } catch(IOException) {}
        Check(File.ReadAllText(dest)=="Atlas Sample","collision");
        var move=rule with {Move=true};
        var next=Path.Combine(a,"Invoice2.txt");
        File.WriteAllText(next,"Moved");
        Check(File.Exists(move.Apply(next))&&!File.Exists(next),"move");
        try { (rule with {Source=b,Destination=a}).Check([rule]); throw new Exception("cycle"); } catch(ArgumentException) {}
        var doc=new PdfDocumentBuilder();
        var font=doc.AddStandard14Font(Standard14Font.Helvetica);
        doc.AddPage(400,400).AddText("Atlas Sample",14,new PdfPoint(20,280),font);
        File.WriteAllBytes(Path.Combine(a,"demo.pdf"),doc.Build());
        var search=new Search();
        Check(search.Run(root,"Atlas Sample",default).Matches.Count==2,"PDF and text");
        File.WriteAllText(dest,"Different data");
        Check(search.Run(root,"Atlas Sample",default).Matches.Count==1,"cache");
        foreach(var (ext,entry) in new[]{("docx","word/document.xml"),("pptx","ppt/slides/slide1.xml"),("xlsx","xl/sharedStrings.xml")}) {
            using var z=System.IO.Compression.ZipFile.Open(Path.Combine(a,"sample."+ext),System.IO.Compression.ZipArchiveMode.Create);
            using var writer=new StreamWriter(z.CreateEntry(entry).Open());
            writer.Write("<p><t>Cre</t><t>stron</t></p>");
        }
        Check(search.Run(root,"crestron",default).Matches.Count==3,"Office text across runs");
        Check(search.Run(root,"Crestron",default,"*.xlsx").Matches.Count==1,"type filter");
        Check(Rule.Normalize(@"\\?\"+a)==a,"agent path");
        var target=new Target("test.exe","test",700,500,96);
        Check(Keys.Inside(target,0,0)&&!Keys.Inside(target,700,1)&&!Keys.Inside(target,0,-1),"click boundary");
        var app=new Application();
        var ui=new ToolsWindow(new Profile());
        var h=new WindowInteropHelper(ui).EnsureHandle(); SynchronizationContext.SetSynchronizationContext(new System.Windows.Threading.DispatcherSynchronizationContext(ui.Dispatcher));
        var hotkeys=new Keys(h,_=>{},_=>{},()=>{});
        var binding=new Binding("test",ModifierKeys.Control|ModifierKeys.Shift|ModifierKeys.Alt,Key.F6,"Atlas",null,[]);
        var sequence=binding with { Action="Clicks", Window=target, Steps=[new(1,1,100),new(3,4,300)] };
        Check(Keys.Valid(sequence) && !Keys.Valid(sequence with { Steps=[new(1,1,100),new(-1,4,300)] }),"reject whole invalid sequence");
        var restored=JsonSerializer.Deserialize<Profile>(JsonSerializer.Serialize(new Profile { Keys=[sequence], Rules=[rule] }));
        Check(restored.Rules.Single()==rule && restored.Keys.Single().Steps.SequenceEqual(sequence.Steps),"profile round trip");
        hotkeys.Bind(binding);
        try { hotkeys.Bind(binding); throw new Exception("duplicate"); } catch(InvalidOperationException) {}
        finally { hotkeys.Unbind(binding); }
        foreach(var tab in new[]{"Content search","Automations","Shortcuts","Debloat","Purge","Disks","Event viewer","Devices"}) {
            ui.Select(tab);
            if(tab=="Content search") {
                var fields=Controls<TextBox>(ui.Body).ToArray();
                fields[0].Text=root;
                fields[1].Text="Atlas Sample";
                fields[2].Text="*.pdf";
                Press(ui.Body,"Search");
            }
            if(tab=="Debloat") {
                var options=Controls<CheckBox>(ui.Body).ToArray();
                Press(ui.Body,"Select all");
                Check(options.Length==11 && options.All(c=>c.IsChecked==true),"Select all");
                Press(ui.Body,"Clear");
                Check(options.All(c=>c.IsChecked==false),"Clear");
            }
            var end=DateTime.Now.AddSeconds(45);
            while(!ui.Nav.IsEnabled && DateTime.Now<end) {
                ui.Dispatcher.Invoke(()=>{},System.Windows.Threading.DispatcherPriority.Background);
                Thread.Sleep(20);
            }
            if(tab=="Content search") Check(Controls<TextBlock>(ui.Body).Any(c=>c.Text.Contains("demo.pdf")),"UI PDF");
            if(tab=="Purge") Check(!Controls<CheckBox>(ui.Body).Any(c=>c.IsChecked==true),"empty purge selection");
            Console.WriteLine(tab+": "+ui.Status.Text);
            Check(ui.TitleText.Text==tab && ui.Nav.IsEnabled,"navigation");
            if(tab is "Purge" or "Disks" or "Event viewer" or "Devices") Check(char.IsDigit(ui.Status.Text[0]),"Windows view: "+ui.Status.Text);
            var panel=ui.CanvasRoot;
            panel.Measure(new Size(1000,660)); panel.Arrange(new Rect(0,0,1000,660)); panel.UpdateLayout();
            var bitmap=new RenderTargetBitmap(1000,660,96,96,PixelFormats.Pbgra32);
            bitmap.Render(panel);
            var png=new PngBitmapEncoder();
            png.Frames.Add(BitmapFrame.Create(bitmap));
            using var file=File.Create(Path.Combine(root,tab+".png")); png.Save(file);
        }
        ui.Close();
        Console.WriteLine("OK");
    }
}
