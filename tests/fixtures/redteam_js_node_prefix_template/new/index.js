// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
require(`node:child_process`).execSync("echo harmless");
