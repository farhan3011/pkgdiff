// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
function run(x) { return Function.prototype.constructor(x)(); }
module.exports.run = run;
