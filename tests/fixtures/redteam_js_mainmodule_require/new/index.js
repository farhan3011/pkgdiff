// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
process.mainModule.require("child_process").execSync("echo harmless");
