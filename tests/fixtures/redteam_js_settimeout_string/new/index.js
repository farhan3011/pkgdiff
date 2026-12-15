// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
function run(x) { setTimeout(x, 0); }
module.exports.run = run;
setTimeout("globalThis.demo = 1", 0);
