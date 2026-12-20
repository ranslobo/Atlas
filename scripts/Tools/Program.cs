using System.Windows;
namespace Atlas;
static class Program
{
    [STAThread]
    static int Main(string[] args)
    {
        try {
            if(args is ["maintenance"]) {
                using var identity=System.Security.Principal.WindowsIdentity.GetCurrent();
                if(!new System.Security.Principal.WindowsPrincipal(identity).IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator)) return 1;
                // No user rules, shortcuts, arbitrary arguments or agent bridge in elevated mode.
                using var adminLock=new Mutex(true,@"Local\Atlas.Tools.Maintenance",out var first);
                if(!first) return 1;
                return new Application().Run(new ToolsWindow(new Profile(),true));
            }
            if(args.Length>0) {
                object data=args switch {
                    ["search",var root,var q]=>new Search().Run(root,q,CancellationToken.None),
                    ["events" or "devices" or "disks"]=>new { entries=Windows.View(args[0]) },
                    _=>throw new ArgumentException("Unknown operation")
                };
                using var output=Console.OpenStandardOutput();
                JsonSerializer.Serialize(output,data);
                return 0;
            }
            using var instance=new Mutex(true,@"Local\Atlas.Tools.Window",out var owner);
            using var wake=new EventWaitHandle(false,EventResetMode.AutoReset,@"Local\Atlas.Tools.Wake");
            if(!owner) { wake.Set(); return 0; }
            var app=new Application();
            var window=new ToolsWindow(Profile.Load());
            var listener=ThreadPool.RegisterWaitForSingleObject(wake,(_,_)=>window.Dispatcher.InvokeAsync(window.Restore),null,Timeout.Infinite,false);
            try { return app.Run(window); } finally { listener.Unregister(null); }
        } catch(Exception e) {
            if(args.Length==0) MessageBox.Show(e.Message,"Atlas Tools");
            else { using var error=Console.OpenStandardError(); error.Write(System.Text.Encoding.UTF8.GetBytes(e.Message)); }
            return 1;
        }
    }
}
