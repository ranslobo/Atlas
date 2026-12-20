using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
namespace Atlas;
public partial class ToolsWindow
{
    void StartWatch(Rule r) {
        var w=new Watch(r.Check(profile.Rules),Say);
        try { w.Start(); watchers.Add(r,w); } catch { w.Dispose(); throw; }
    }
    void RulesPage() {
        Description.Text="Copy or move new files automatically. Existing files are never processed or overwritten.";
        var source=Field(folder,420); var dest=Field("",420); var pattern=Field("*Invoice*.pdf",210);
        var move=new CheckBox {Content="Move instead of copy"};
        void Import() {
            var rule=JsonSerializer.Deserialize<Rule>(Clipboard.GetText())??throw new ArgumentException("Copy a rule from the Atlas agent.");
            source.Text=rule.Source; dest.Text=rule.Destination; pattern.Text=rule.Pattern; move.IsChecked=rule.Move;
            Say("Draft imported. Check both folders and the action before saving.");
        }
        void Save() {
            var draft=new Rule(source.Text,dest.Text,pattern.Text,move.IsChecked==true).Check(profile.Rules);
            if(profile.Rules.Any(r=>r with {Enabled=false}==draft)) throw new ArgumentException("Rule already exists.");
            profile.Rules.Add(draft);
            try { profile.Save(); } catch { profile.Rules.Remove(draft); throw; }
            Select(page); Say("Saved as disabled. Enable below to start watching.");
        }
        Body.Children.Add(Card(Label("Watch folder",14,"#384D68",true),Line(source,Btn("Browse…",()=>Browse(source))),
            Label("Destination",14,"#384D68",true),Line(dest,Btn("Browse…",()=>Browse(dest))),
            Line(Label("Filename"),pattern,move),Line(Btn("Save rule",Save,Primary),Btn("Paste agent draft",Import))));
        Body.Children.Add(Label("Saved rules",16,"#384D68",true));
        foreach(var r in profile.Rules) {
            var active=watchers.ContainsKey(r);
            void Update(bool remove) {
                var next=r with {Enabled=!active};
                if(!remove && !active) {
                    if(!Confirm($"Automatically {(r.Move?"move":"copy")} new {r.Pattern} files?\n\nFrom {r.Source}\nTo {r.Destination}")) return;
                    StartWatch(next);
                } else if(watchers.Remove(r,out var watcher)) watcher.Dispose();
                if(remove) profile.Rules.Remove(r);
                else profile.Rules[profile.Rules.IndexOf(r)]=next;
                try { profile.Save(); } catch {
                    if(watchers.Remove(next,out var added)) added.Dispose();
                    profile.Rules.Remove(next);
                    profile.Rules.Add(r);
                    if(active) StartWatch(r);
                    throw;
                }
                Select(page);
            }
            Body.Children.Add(Card(Label((active?"ON   ":r.Enabled?"UNAVAILABLE   ":"OFF   ")+(r.Move?"Move ":"Copy ")+r.Pattern,15,Primary,true),
                Label(r.Source+"   →   "+r.Destination),Line(Btn(active?"Pause":"Enable",()=>Update(false)),Btn("Delete rule",()=>Update(true)))));
        }
        Say($"{watchers.Count} active rules   /   Top-level files only");
    }
    string keyName="";
    Key shortcut;
    ModifierKeys modifiers;
    string chosen="Clicks";
    void KeysPage() {
        Description.Text="Assign global shortcuts to Atlas tools or a sequence of left clicks in one application.";
        var name=Field(keyName,218);
        name.TextChanged+=(_,_)=>keyName=name.Text;
        var combo=Field(shortcut==Key.None?"Press shortcut here":$"{modifiers} + {shortcut}",170);
        combo.IsReadOnly=true;
        combo.PreviewKeyDown+=(_,ev)=>{
            var k=ev.Key==Key.System?ev.SystemKey:ev.Key;
            if(k==Key.Tab) return;
            ev.Handled=true;
            if(k is >=Key.A and <=Key.Z or >=Key.D0 and <=Key.D9 or >=Key.F1 and <=Key.F11) {
                shortcut=k; modifiers=Keyboard.Modifiers; combo.Text=$"{modifiers} + {k}";
            } else Say("Use Ctrl or Alt with a letter, number or F1–F11.");
        };
        var action=new ComboBox { ItemsSource=new[]{"Clicks","Atlas","Argus"}.Concat(tabs.Keys), SelectedItem=chosen,Width=148,Margin=new(0,4,10,4),Padding=new(8,6,6,6) };
        var delay=Field(keys.Delay.ToString(),75);
        void Begin() {
            if(!int.TryParse(delay.Text,out int ms)||ms is <100 or >10000) throw new ArgumentException("Choose a delay from 100 to 10000 ms.");
            keys.Delay=ms;
            chosen="Clicks";
            keys.Start();
            Say("Hover a point in the target app and press F8. Finish with F9.");
            WindowState=WindowState.Minimized;
        }
        var recorder=Card(Label("Click sequence",16,"#243655",true),
            Label("Start recording, then switch to your app. Hover and press F8 to mark each point. Click manually to advance. Press F9 to return. Hold Esc to stop playback."),
            Line(Label("Delay per click (ms)"),delay,Btn("Start recording",Begin),Btn("Finish",()=>keys.End())),
            Label(keys.Target is {} t?$"{Path.GetFileName(t.Program)}   /   {t.Width} × {t.Height}   /   {keys.Points.Count} points":"No points yet",14,Primary,true),
            Label(string.Join("   →   ",keys.Points.Select(p=>$"{p.X}, {p.Y}")),13));
        void Toggle()=>recorder.Visibility=chosen=="Clicks"?Visibility.Visible:Visibility.Collapsed;
        action.SelectionChanged+=(_,_)=>{chosen=(string)action.SelectedItem; Toggle();};
        Toggle();
        void Add() {
            if(string.IsNullOrWhiteSpace(keyName)) throw new ArgumentException("Name the shortcut.");
            if(chosen=="Clicks" && keys.Points.Count==0) throw new ArgumentException("Record at least one point first.");
            var b=new Binding(keyName,modifiers,shortcut,chosen,chosen=="Clicks"?keys.Target:null,chosen=="Clicks"?keys.Points.ToArray():[]);
            keys.Bind(b);
            profile.Keys.Add(b);
            try { profile.Save(); } catch { profile.Keys.Remove(b); keys.Unbind(b); throw; }
            shortcut=Key.None; keyName=""; keys.Reset(); Select(page);
        }
        Body.Children.Add(Card(Label("Name, action and key combination",14,"#384D68",true),Line(name,action,combo),Line(Btn("Save shortcut",Add,Primary))));
        Body.Children.Add(recorder);
        Body.Children.Add(Label("Saved shortcuts",16,"#384D68",true));
        foreach(var b in profile.Keys) {
            void Change() {
                var next=b with {Key=shortcut,Modifiers=modifiers};
                if(shortcut==Key.None) throw new ArgumentException("Press the new combination in the shortcut field above.");
                keys.Bind(next);
                var index=profile.Keys.IndexOf(b);
                profile.Keys[index]=next;
                try { profile.Save(); } catch { keys.Unbind(next); profile.Keys[index]=b; throw; }
                keys.Unbind(b);
                shortcut=Key.None; Select(page);
            }
            Body.Children.Add(Card(Label((keys.Active(b)?"":"Inactive / ")+b.Combo+"    /    "+b.Name,15,Primary,true),
                Label(b.Window is {} t2?$"{t2.Program} · {b.Steps.Length} clicks":b.Action),
                Line(Btn("Use new shortcut",Change),Btn("Remove",()=>{
                    profile.Keys.Remove(b);
                    try { profile.Save(); } catch { profile.Keys.Add(b); throw; }
                    keys.Unbind(b); Select(page);
                }))));
        }
        Body.Children.Add(Card(Label("Atlas defaults",14,"#384D68",true),
            Label("Win + E   ·   Open Atlas (optional at setup)\nCtrl + ~   ·   Filee wheel in Atlas\nSpace   ·   DirectLook preview in Atlas")));
        Say("Use Ctrl or Alt with a letter, number or F1–F11. Keep the same layout for replay.");
    }
}
