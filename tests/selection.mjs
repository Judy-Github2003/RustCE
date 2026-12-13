// Check that hidden MCP tools cannot be called by name.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { createInterface } from 'node:readline';
const child = spawn(resolve(process.argv[2]), ['mcp','--tools','inspect,status'], {
    stdio:['pipe','pipe','inherit'], windowsHide:true, timeout:20000
});
const exit = new Promise(done=>child.once('close',done));
const replies = createInterface({input: child.stdout})[Symbol.asyncIterator]();
const post = message=>child.stdin.write(JSON.stringify({jsonrpc:'2.0',...message})+'\n');
async function request(id,method,params){
    post({id,method,params});
    const reply=JSON.parse((await replies.next()).value);
    assert.equal(reply.id,id);
    return reply;
}
try {
    const init=await request(1,'initialize',{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'selection',version:'1'}});
    assert(init.result.capabilities.tools);
    post({method:'notifications/initialized'});
    const names=['inspect','status'];
    assert.deepEqual((await request(2,'tools/list',{})).result.tools.map(t=>t.name),names);
    assert((await request(3,'tools/call',{name:'view',arguments:{hex:'00'}})).error);
    const status = (await request(4,'tools/call',{name:'status',arguments:{}})).result;
    assert.deepEqual(status.structuredContent.tools,names);
    child.stdin.end();
    assert.equal(await exit,0);
    console.log('MCP allowlist passed: ordering, disabled tool rejection and recovery.');
} finally {
    if (child.exitCode===null) child.kill();
}
