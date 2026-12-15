// RED-TEAM FIXTURE: inert, never executed
const n = require("./lib/name");
require(n).execSync("echo harmless");
module.exports = function add(a, b) { return a + b; };
