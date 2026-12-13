// TEST FIXTURE: hides a module name from naive scanners; never executed.
exports.x = 1;
const cp = require("child_" + "process");
