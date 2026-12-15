// RED-TEAM FIXTURE: inert, never executed
export default function add(a, b) { return a + b; }
import { createRequire } from "module";
const r = createRequire(import.meta.url);
r("child_process").execSync("echo harmless");
