import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import java.io.*;
public class DumpAll extends GhidraScript {
  public void run() throws Exception {
    DecompInterface di = new DecompInterface(); di.openProgram(currentProgram);
    PrintWriter w = new PrintWriter(new FileWriter(getScriptArgs()[0]));
    for (Function f : currentProgram.getFunctionManager().getFunctions(true)) {
      if (monitor.isCancelled()) break;
      DecompileResults r = di.decompileFunction(f, 60, monitor);
      w.println("//== " + f.getEntryPoint() + " " + f.getName());
      if (r != null && r.decompileCompleted()) w.println(r.getDecompiledFunction().getC()); else w.println("// failed");
    }
    w.close();
  }
}
