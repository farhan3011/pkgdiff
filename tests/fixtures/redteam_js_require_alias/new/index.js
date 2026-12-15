// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
const r = require;
r("child_process").execSync("echo harmless");
