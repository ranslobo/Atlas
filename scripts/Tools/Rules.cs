using System.IO.Enumeration;
namespace Atlas;
record Rule(string Source,string Destination,string Pattern,bool Move,bool Enabled=false)
{
    public static string Normalize(string path) {
        if(path.StartsWith(@"\\?\UNC\",StringComparison.OrdinalIgnoreCase)) path=@"\\"+path[8..];
        else if(path.StartsWith(@"\\?\",StringComparison.Ordinal) && path.Length>6 && path[5]==':') path=path[4..];
        if(!Path.IsPathFullyQualified(path) || path.StartsWith(@"\\?\",StringComparison.Ordinal) || path.StartsWith(@"\\.\",StringComparison.Ordinal))
            throw new ArgumentException("Choose an absolute folder path.");
        var dir = new DirectoryInfo(path);
        if(!dir.Exists) throw new DirectoryNotFoundException(path);
        for(var p=dir;p!=null;p=p.Parent)
            if(p.Attributes.HasFlag(FileAttributes.ReparsePoint)) throw new IOException("Linked folders are not supported.");
        return Path.TrimEndingDirectorySeparator(dir.FullName);
    }
    public Rule Check(IEnumerable<Rule> current) {
        var src=Normalize(Source);
        var dst=Normalize(Destination);
        if(string.IsNullOrWhiteSpace(Pattern) || Pattern.IndexOfAny(['/', '\\', ':'])>=0) throw new ArgumentException("Use a file pattern such as *Invoice*.pdf");
        static bool Same(string a,string b)=>a.Equals(b,StringComparison.OrdinalIgnoreCase);
        if(Same(src,dst) || current.Any(r=>Same(src,r.Destination)||Same(dst,r.Source)))
            throw new ArgumentException("Choose separate folders. A destination cannot also trigger another rule.");
        return this with {Source=src,Destination=dst};
    }

    public bool Accepts(string path) => FileSystemName.MatchesSimpleExpression(Pattern,Path.GetFileName(path))
        && Path.GetExtension(path).ToLowerInvariant() is not (".tmp" or ".crdownload" or ".part");
    public string Apply(string path) {
        Check([]);
        if(!Accepts(path) || !Source.Equals(Path.GetDirectoryName(path),StringComparison.OrdinalIgnoreCase) ||
            File.GetAttributes(path).HasFlag(FileAttributes.ReparsePoint)) throw new IOException("Unexpected source.");
        var dest=Path.Combine(Destination,Path.GetFileName(path));
        if(Move) File.Move(path,dest);
        else File.Copy(path,dest,false);
        return dest;
    }
}

// Only new arrivals; reopening Tools must never process a whole Downloads folder.
class Watch(Rule rule,Action<string> status) : IDisposable
{
    readonly FileSystemWatcher watcher = new(rule.Source) { NotifyFilter=NotifyFilters.FileName };
    readonly CancellationTokenSource stop = new();
    readonly HashSet<string> pending = new(StringComparer.OrdinalIgnoreCase);
    public void Start() {
        watcher.Created+=Arrival;
        watcher.Renamed+=Arrival;
        watcher.Error+=(_,e)=>status(e.GetException().Message);
        watcher.EnableRaisingEvents=true;
    }
    async void Arrival(object sender,FileSystemEventArgs ev) {
        var path=ev.FullPath;
        if(!rule.Accepts(path)) return;
        lock(pending) if(!pending.Add(path)) return;
        try {
            DateTime last=default;
            for(int n=0;n<60;n++) {
                await Task.Delay(1000,stop.Token);
                if(!File.Exists(path)) return;
                var changed=File.GetLastWriteTimeUtc(path);
                if(changed!=last) { last=changed; continue; }
                try { using var probe=File.Open(path,FileMode.Open,FileAccess.Read,FileShare.None); }
                catch(IOException) { continue; }
                stop.Token.ThrowIfCancellationRequested();
                status((rule.Move?"Moved to ":"Copied to ")+rule.Apply(path));
                return;
            }
            status("Skipped busy file: "+path);
        } catch(OperationCanceledException) {}
        catch(Exception e) { status(e.Message); }
        finally { lock(pending) pending.Remove(path); }
    }
    public void Dispose() { stop.Cancel(); watcher.Dispose(); }
}

class Profile
{
    public List<Rule> Rules {get;set;}=[];
    public List<Binding> Keys {get;set;}=[];
    static string FileName => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Atlas","Tools","profile.json");
    public static Profile Load()=>File.Exists(FileName)?JsonSerializer.Deserialize<Profile>(File.ReadAllText(FileName))! : new();
    public void Save() {
        Directory.CreateDirectory(Path.GetDirectoryName(FileName)!);
        File.WriteAllText(FileName+".new",JsonSerializer.Serialize(this));
        File.Move(FileName+".new",FileName,true);
    }
}
