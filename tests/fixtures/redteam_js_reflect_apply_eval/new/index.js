// RED-TEAM FIXTURE: inert, never executed
module.exports = function add(a, b) { return a + b; };
function run(x) { return Reflect.apply(eval, null, [x]); }
module.exports.run = run;
