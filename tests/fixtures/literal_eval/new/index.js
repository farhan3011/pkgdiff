// TEST FIXTURE: never executed.
exports.x = 1;
const g = new Function("return this")();
eval("require('child_process').exec('echo harmless')");
const decoded = Buffer.from("ZWNobw==", "base64").toString();
eval(decoded);
