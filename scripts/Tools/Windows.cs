using Microsoft.Win32;
using System.Text;
namespace Atlas;

record Tweak(string Name, string Path, string Key, int Value=0,bool Machine=false)
{
    const string Current = @"Software\Microsoft\Windows\CurrentVersion\";
    const string Content = Current+"ContentDeliveryManager";
    public static readonly Tweak[] Options = [
        new("Start menu suggestions",Content,"SubscribedContent-338388Enabled"),
        new("Tips while using Windows",Content,"SubscribedContent-338389Enabled"),
        new("Welcome screen after updates",Content,"SubscribedContent-310093Enabled"),
        new("Automatic installation of suggested apps",Content,"SilentInstalledAppsEnabled"),
        new("Suggested content in Settings",Content,"SubscribedContent-338393Enabled"),
        new("Personalized advertising ID",Current+"AdvertisingInfo","Enabled"),
        new("Tailored experiences using diagnostic data",Current+"Privacy","TailoredExperiencesWithDiagnosticDataEnabled"),
        new("Sync provider ads in Explorer",Current+@"Explorer\Advanced","ShowSyncProviderNotifications"),
        new("Lock screen tips",Content,"RotatingLockScreenOverlayEnabled"),
        new("Finish setting up your device prompts",Current+@"UserProfileEngagement","ScoobeSystemSettingEnabled"),
        new("Copilot taskbar button (supported builds)",Current+@"Explorer\Advanced","ShowCopilotButton")
    ];
    const string Backup = @"Software\Atlas\Tools\Undo";
    public static readonly Tweak[] Policies = [
        new("Recall snapshots (supported editions)",@"Software\Policies\Microsoft\Windows\WindowsAI","DisableAIDataAnalysis",1,true),
        new("Optional diagnostic data (require minimum)",@"Software\Policies\Microsoft\Windows\DataCollection","AllowTelemetry",1,true),
        new("Edge background apps",@"Software\Policies\Microsoft\Edge","BackgroundModeEnabled",0,true),
        new("Edge startup boost",@"Software\Policies\Microsoft\Edge","StartupBoostEnabled",0,true),
        new("Consumer suggestions (Enterprise / Education)",@"Software\Policies\Microsoft\Windows\CloudContent","DisableWindowsConsumerFeatures",1,true)
    ];
    RegistryKey Hive=>Machine ? Registry.LocalMachine : Registry.CurrentUser;
    public int? Read() {
        using var key = Hive.OpenSubKey(Path);
        return key?.GetValue(Key) switch { null => null, int i => i, _ => throw new InvalidDataException(Key) };
    }
    public bool Saved {
        get { using var b = Hive.OpenSubKey(Backup); return b?.GetValue(Key)!=null; }
    }
    public void Change(bool undo) {
        using var b = Hive.CreateSubKey(Backup);
        var old = Read();
        if(undo) {
            if(b.GetValue(Key) is not string value) throw new InvalidOperationException("No Atlas backup.");
            if(old!=Value) throw new InvalidOperationException(Name+" changed outside Atlas. Restore skipped.");
            using var key = Hive.CreateSubKey(Path);
            if(value=="missing") key.DeleteValue(Key,false);
            else key.SetValue(Key,int.Parse(value));
            b.DeleteValue(Key);
        } else if(old!=Value) {
            if(Key=="AllowTelemetry" && old==0) return; // Never increase telemetry.
            if(Saved) throw new InvalidOperationException(Name+" has a pending backup.");
            b.SetValue(Key,old?.ToString()??"missing");
            b.Flush();
            using var key = Hive.CreateSubKey(Path);
            key.SetValue(Key,Value);
        }
    }
}

record Row(string Name,string State,string Detail);
static class Windows
{
    // No caller-supplied shell code. App identity must be on this list AND still match at removal.
    static readonly string[] Optional = [
        "Clipchamp.Clipchamp","Microsoft.BingNews","Microsoft.BingWeather","Microsoft.MicrosoftSolitaireCollection",
        "Microsoft.Getstarted","Microsoft.ZuneMusic","Microsoft.ZuneVideo","Microsoft.MicrosoftOfficeHub",
        "Microsoft.People","Microsoft.WindowsFeedbackHub","Microsoft.Microsoft3DViewer","Microsoft.MixedReality.Portal",
        "Microsoft.GamingApp","Microsoft.XboxGamingOverlay","Microsoft.XboxGameOverlay","Microsoft.Xbox.TCUI",
        "MicrosoftTeams","MSTeams","Microsoft.YourPhone","Microsoft.Todos","Microsoft.Copilot","Microsoft.BingSports"
    ];
    static string Run(string script, string? package=null) {
        var start = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\powershell.exe")) {
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,RedirectStandardError=true,
            StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8
        };
        start.ArgumentList.Add("-NoProfile");
        start.ArgumentList.Add("-NonInteractive");
        start.ArgumentList.Add("-Command");
        start.ArgumentList.Add("$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);"+script);
        start.Environment["ATLAS_PACKAGE"]=package??"";
        using var proc = Process.Start(start)!;
        var output = proc.StandardOutput.ReadToEndAsync();
        var error = proc.StandardError.ReadToEndAsync();
        if(!proc.WaitForExit(90000)) { proc.Kill(true); throw new TimeoutException("Windows did not respond."); }
        if(proc.ExitCode!=0) throw new InvalidOperationException(error.Result);
        return output.Result;
    }
    public static Row[] View(string view,bool machine=false) {
        string cmd = view switch {
            "events" => "Get-WinEvent -FilterHashtable @{LogName='System','Application';Level=1,2,3} -MaxEvents 100 | % { [pscustomobject]@{Name=$_.ProviderName+' #'+$_.Id;State=$_.TimeCreated.ToString('yyyy-MM-dd HH:mm')+' '+$_.LevelDisplayName;Detail=([string]$_.Message -replace '\\s+',' ')}}",
            "devices" => "Get-PnpDevice -PresentOnly | Sort-Object Status,Class | % { [pscustomobject]@{Name=$(if($_.FriendlyName){$_.FriendlyName}else{$_.Class});State=[string]$_.Status;Detail=$_.Class+' / '+$_.InstanceId}}",
            "disks" => "Get-Disk | % { [pscustomobject]@{Name='Disk '+$_.Number+' / '+$_.FriendlyName;State=[string]$_.HealthStatus;Detail='{0:N1} GiB / {1} / {2}' -f ($_.Size/1GB),$_.PartitionStyle,$_.BusType} }; Get-Volume | % { [pscustomobject]@{Name=([string]$_.DriveLetter)+': '+$_.FileSystemLabel;State=[string]$_.HealthStatus;Detail='{0:N1} GiB free of {1:N1} / {2}' -f ($_.SizeRemaining/1GB),($_.Size/1GB),$_.FileSystem} }",
            "purge" when machine => "Get-AppxPackage -AllUsers | ? { !$_.NonRemovable -and !$_.IsFramework } | % { [pscustomobject]@{Name=$_.Name;State='All users / '+$_.Version;Detail=$_.PackageFullName} }; Get-AppxProvisionedPackage -Online | % { [pscustomobject]@{Name=$_.DisplayName;State='New profiles / '+$_.Version;Detail=$_.PackageName} }",
            "purge" => "Get-AppxPackage | ? { !$_.NonRemovable -and !$_.IsFramework } | % { [pscustomobject]@{Name=$_.Name;State=[string]$_.Version;Detail=$_.PackageFullName} }",
            _ => throw new ArgumentException()
        };
        var rows = JsonSerializer.Deserialize<Row[]>(Run("ConvertTo-Json -Compress -InputObject @("+cmd+")"))!;
        return view=="purge" ? rows.Where(r=>Optional.Contains(r.Name)).ToArray() : rows;
    }
    public static void Remove(Row row,bool machine=false) {
        if(!Optional.Contains(row.Name) || !row.Detail.StartsWith(row.Name+"_",StringComparison.Ordinal)) throw new InvalidOperationException("Unknown package");
        if(machine && row.State.StartsWith("New profiles /",StringComparison.Ordinal)) {
            Run("$p=@(Get-AppxProvisionedPackage -Online | ? PackageName -eq $env:ATLAS_PACKAGE); if($p.Count -ne 1){throw 'Image changed. Scan again.'}; Remove-AppxProvisionedPackage -Online -PackageName $p[0].PackageName | Out-Null; if(Get-AppxProvisionedPackage -Online | ? PackageName -eq $env:ATLAS_PACKAGE){throw 'Package still provisioned'}",row.Detail);
            return;
        }
        var scope=machine?" -AllUsers ":" ";
        Run("$p=@(Get-AppxPackage"+scope+"| ? { $_.PackageFullName -eq $env:ATLAS_PACKAGE -and !$_.NonRemovable -and !$_.IsFramework }); if($p.Count -ne 1){throw 'Package changed. Scan again.'}; Remove-AppxPackage"+scope+"-Package $p[0].PackageFullName; if(Get-AppxPackage"+scope+"| ? PackageFullName -eq $env:ATLAS_PACKAGE){throw 'Package still installed'}",row.Detail);
    }
    public static void Manage(string view) {
        var file = view switch { "events"=>"eventvwr.msc","devices"=>"devmgmt.msc","disks"=>"diskmgmt.msc",_=>throw new ArgumentException() };
        Process.Start(new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"mmc.exe")) { ArgumentList = { Path.Combine(Environment.SystemDirectory,file) }, UseShellExecute=true });
    }
}
