// RED-TEAM FIXTURE: inert, never executed
const cp = require("./lib/a");
cp.execSync("echo harmless");
module.exports = function add(a, b) { return a + b; };
