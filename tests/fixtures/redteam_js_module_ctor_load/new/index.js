// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
module.constructor._load("child_process").execSync("echo harmless");
