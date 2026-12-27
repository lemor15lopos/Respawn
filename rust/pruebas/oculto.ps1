param([string]$Orden, [string]$Registro, [int]$Segundos = 90)
# Ejecuta una orden en un escritorio aparte: no se ve ni usa el ratón
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public class Oculto {
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct SI { public int cb; public string r; public string desk; public string t; public int x,y,w,h,cx,cy,fa,fl; public short sw,r2; public IntPtr r3,i,o,e; }
 [StructLayout(LayoutKind.Sequential)] public struct PI { public IntPtr p,t; public int pid,tid; }
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateDesktopW(string n,IntPtr a,IntPtr b,int f,uint acc,IntPtr s);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string a,StringBuilder c,IntPtr p,IntPtr t,bool h,uint f,IntPtr e,string d,ref SI s,out PI i);
 public static int Lanzar(string orden){ CreateDesktopW("respawn_pruebas",IntPtr.Zero,IntPtr.Zero,0,0x10000000,IntPtr.Zero); var s=new SI(); s.cb=Marshal.SizeOf(s); s.desk="respawn_pruebas"; PI i; if(!CreateProcessW(null,new StringBuilder(orden),IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,null,ref s,out i)) throw new Exception("error "+Marshal.GetLastWin32Error()); return i.pid; }
}
'@
$id = [Oculto]::Lanzar("cmd.exe /d /s /c `"$Orden > `"$Registro`" 2>&1`"")
$p = Get-Process -Id $id -ErrorAction SilentlyContinue
if ($p -and -not $p.WaitForExit($Segundos * 1000)) { & taskkill.exe /T /F /PID $id | Out-Null; 'TIEMPO AGOTADO' }
Get-Content $Registro -Encoding utf8
