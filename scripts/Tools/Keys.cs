using System.Runtime.InteropServices;
using System.Windows.Input;
using System.Windows.Interop;
using System.Text;

namespace Atlas;
record Target(string Program,string ClassName,int Width,int Height,uint Dpi);
record Step(int X,int Y,int Wait);
record Binding(string Name,ModifierKeys Modifiers,Key Key,string Action,Target? Window,Step[] Steps)
{
    public string Combo => Modifiers.ToString().Replace(", "," + ")+" + "+Key;
}
class Keys(nint handle,Action<string> status,Action<string> open,Action recorded)
{
    [StructLayout(LayoutKind.Sequential)] struct Pt { public int X,Y; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left,Top,Right,Bottom; }
    [StructLayout(LayoutKind.Explicit, Size=40)] struct Input { [FieldOffset(20)] public uint Flags; }
    [DllImport("user32")] static extern bool RegisterHotKey(nint h,int id,uint modifiers,int key);
    [DllImport("user32")] static extern bool UnregisterHotKey(nint h,int id);
    [DllImport("user32")] static extern nint GetForegroundWindow();
    [DllImport("user32")] static extern nint WindowFromPoint(Pt p);
    [DllImport("user32")] static extern nint GetAncestor(nint h,int flags);
    [DllImport("user32")] static extern uint GetDpiForWindow(nint h);
    [DllImport("user32")] static extern bool GetClientRect(nint h,out Rect rect);
    [DllImport("user32")] static extern bool GetCursorPos(out Pt pos);
    [DllImport("user32")] static extern bool ClientToScreen(nint h,ref Pt pos);
    [DllImport("user32")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32")] static extern uint SendInput(uint count,Input[] input,int size);
    [DllImport("user32")] static extern short GetAsyncKeyState(int vk);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(nint h,out int pid);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetClassName(nint h,StringBuilder cls,int size);

    readonly Dictionary<int,Binding> active=[];
    public readonly List<Step> Points=[];
    public Target? Target {get;private set;}
    int next=10;
    bool capturing,playing;
    nint captureWindow;
    public void Bind(Binding b) {
        if((b.Modifiers==ModifierKeys.Control && b.Key is Key.A or Key.C or Key.V or Key.X or Key.Y or Key.Z or Key.S or Key.F or Key.P or Key.O or Key.W or Key.T) ||
            (b.Modifiers & (ModifierKeys.Control|ModifierKeys.Alt))==0 || b.Key==Key.None ||
            b.Key==Key.F12 || (b.Modifiers==ModifierKeys.Control && b.Key==Key.Oem3))
            throw new ArgumentException("Use Ctrl or Alt with a non-reserved key.");
        if(!RegisterHotKey(handle,next,(uint)b.Modifiers|0x4000,KeyInterop.VirtualKeyFromKey(b.Key)))
            throw new InvalidOperationException("Shortcut already in use: "+b.Combo);
        active.Add(next++,b);
    }
    public void Unbind(Binding b) {
        foreach(var id in active.Where(x=>x.Value==b).Select(x=>x.Key).ToArray()) {
            UnregisterHotKey(handle,id);
            active.Remove(id);
        }
    }
    public bool Active(Binding binding)=>active.ContainsValue(binding);
    public void Reset() { Target=null; Points.Clear(); }
    public void Start() {
        if(playing || capturing) throw new InvalidOperationException("Finish the active sequence first.");
        if(!RegisterHotKey(handle,1,0x4000,0x77)) throw new InvalidOperationException("F8 is busy.");
        if(!RegisterHotKey(handle,2,0x4000,0x78)) { UnregisterHotKey(handle,1); throw new InvalidOperationException("F9 is busy."); }
        capturing=true;
        Target=null;
        Points.Clear();
    }
    public void End() {
        if(!capturing) return;
        capturing=false;
        UnregisterHotKey(handle,1);
        UnregisterHotKey(handle,2);
        recorded();
    }
    static Target Inspect(nint h,out Pt origin) {
        var cls=new StringBuilder(256);
        origin=default;
        GetWindowThreadProcessId(h,out var pid);
        if(pid==Environment.ProcessId || !GetClientRect(h,out var r) || !ClientToScreen(h,ref origin) || GetClassName(h,cls,256)==0)
            throw new InvalidOperationException("Choose another application.");
        using var process=Process.GetProcessById(pid);
        return new(process.MainModule!.FileName,cls.ToString(),r.Right,r.Bottom,GetDpiForWindow(h));
    }
    public static bool Inside(Target t,int x,int y) => x>=0 && y>=0 && x<t.Width && y<t.Height;
    public int Delay=450;
    public static bool Valid(Binding b) => b.Window!=null && b.Steps.Length is >=1 and <=100 &&
        b.Steps.All(s=>Inside(b.Window,s.X,s.Y) && s.Wait is >=100 and <=10000);
    void Capture() {
        nint h=GetForegroundWindow();
        var target=Inspect(h,out var origin);
        if(Points.Count>=100 || (Target!=null && (Target!=target || captureWindow!=h)) ||
            !GetCursorPos(out var at) || GetAncestor(WindowFromPoint(at),2)!=h || !Inside(target,at.X-origin.X,at.Y-origin.Y))
            throw new InvalidOperationException("Point outside the original window or 100-step limit reached.");
        Target=target;
        captureWindow=h;
        Points.Add(new(at.X-origin.X,at.Y-origin.Y,Delay));
        System.Media.SystemSounds.Asterisk.Play();
        status($"{Points.Count} points in {Path.GetFileName(target.Program)} · F9 to finish");
    }
    static bool Down(int vk)=>GetAsyncKeyState(vk)<0;
    static bool ModifiersDown()=>Down(16)||Down(17)||Down(18)||Down(91)||Down(92)||Down(1)||Down(2);
    async Task Play(Binding b) {
        var h=GetForegroundWindow();
        if(!Valid(b) || Inspect(h,out _)!=b.Window)
            throw new InvalidOperationException("Switch to the recorded app with its original window size and scale.");
        playing=true;
        try {
            for(int n=0;n<100 && ModifiersDown();n++) await Task.Delay(20);
            foreach(var step in b.Steps) {

                for(int ms=0;ms<step.Wait;ms+=25) {
                    await Task.Delay(25);
                    if(Down(27) || ModifiersDown() || h!=GetForegroundWindow()) throw new OperationCanceledException("Sequence stopped.");
                }
                if(Inspect(h,out var p)!=b.Window) throw new InvalidOperationException("Window changed.");
                p.X+=step.X; p.Y+=step.Y;
                if(GetAncestor(WindowFromPoint(p),2)!=h || !SetCursorPos(p.X,p.Y)) throw new InvalidOperationException("Point obscured.");
                await Task.Delay(35);
                if(Down(27) || ModifiersDown() || h!=GetForegroundWindow() || !GetCursorPos(out var now) ||
                    now.X!=p.X || now.Y!=p.Y || GetAncestor(WindowFromPoint(now),2)!=h || Inspect(h,out var origin)!=b.Window ||
                    origin.X+step.X!=p.X || origin.Y+step.Y!=p.Y) throw new OperationCanceledException("Sequence stopped.");
                if(SendInput(2,[new(){Flags=2},new(){Flags=4}],40)!=2) throw new IOException("Windows blocked the click.");
            }
            status("Completed "+b.Name);
        } finally { playing=false; }
    }
    async void Trigger(int id) {
        try {
            if(playing) return;
            if(capturing) { if(id==1) Capture(); else if(id==2) End(); return; }
            if(!active.TryGetValue(id,out var b)) return;
            if(b.Action=="Clicks") await Play(b);
            else open(b.Action);
        } catch(Exception e) { status(e.Message); System.Media.SystemSounds.Hand.Play(); }
    }
    public nint Hook(nint hwnd,int msg,nint w,nint l,ref bool handled) {
        if(msg==0x312) { handled=true; Trigger((int)w); }
        return 0;
    }
}
