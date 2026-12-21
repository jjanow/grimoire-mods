# Screenshot of the interactive session (run by winshot.sh as an /IT scheduled task): C:\grim-test\shot.png,
# and the foreground window's title in C:\grim-test\fg.txt.
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public class W {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
}
"@
$s = New-Object System.Text.StringBuilder 256
[W]::GetWindowText([W]::GetForegroundWindow(), $s, 256) | Out-Null
Set-Content C:\grim-test\fg.txt $s.ToString()
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$bmp.Save('C:\grim-test\shot.png')
