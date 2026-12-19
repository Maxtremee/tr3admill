[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$bridge = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__BRIDGE__'))
$device = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__NAME__'))
$ProgressPreference = 'SilentlyContinue'
$fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory(); $md = "$env:windir\System32\WinMetadata\"
$p = New-Object CodeDom.Compiler.CompilerParameters; $p.GenerateInMemory = $true
$p.ReferencedAssemblies.AddRange(@("${fw}System.dll", "${fw}System.Core.dll", "${fw}System.Runtime.dll",
  "${fw}System.Runtime.InteropServices.WindowsRuntime.dll",
  "${md}Windows.Devices.winmd", "${md}Windows.Foundation.winmd", "${md}Windows.Storage.winmd"))
$r = (New-Object Microsoft.CSharp.CSharpCodeProvider).CompileAssemblyFromFile($p, $bridge)
if ($r.Errors.Count) { $r.Errors | % { "state compile error: $_" }; exit 2 }
exit $r.CompiledAssembly.GetType('Bridge').GetMethod('Run').Invoke($null, @($device))
