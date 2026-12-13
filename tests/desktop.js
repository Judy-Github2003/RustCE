// Compiled only with the desktop-test feature. Exercise the actual WebView and Rust bridge.
(async () => {
    const ready = async test => {
        for (let attempt = 0; attempt < 130; attempt++) {
            if (test()) return;
            await new Promise(done => setTimeout(done, 30));
        }
        throw Error('No UI result');
    };
    const byId = id => document.getElementById(id);
    const assert = test => { if(!test)throw Error('Bad UI state'); };
    const show = page => document.querySelector('[data-page="'+page+'"]').click();
    const type = (id,text) => {
        byId(id).value=text;
        byId(id).dispatchEvent(new Event('input',{bubbles:true}));
    };
    const upload = (id,file) => {
        const dt=new DataTransfer();dt.items.add(file);
        byId(id).files=dt.files;
        byId(id).dispatchEvent(new Event('change',{bubbles:true}));
    };
    const clear=()=>{byId('clear').click();byId('doClear').click();};
    try {
        assert(!byId('scanStart').hidden&&byId('scanBody').hidden&&byId('readData').disabled);
        assert(!document.querySelector('textarea:not(:empty)')&&!byId('fields').childElementCount);
        assert(!byId('matches').childElementCount&&byId('export').hidden);
        assert(!/样例|示例|演示|Sample order|Try nested example/i.test(document.body.innerText));
        type('pasteData','32,40,5\n35,40,2');
        byId('readData').click();
        await ready(()=>byId('matches').children.length===3);
        document.querySelector('#matches button').click();
        await ready(()=>!byId('watchPanel').hidden);
        byId('op').value='increased';byId('apply').click();
        await ready(()=>byId('matches').children.length===1);
        byId('undo').click();
        await ready(()=>byId('matches').children.length===3);
        byId('append').click();
        assert(!byId('frameNumbers').value);
        byId('cancelFrame').click();
        clear();
        assert(byId('scanBody').hidden&&!byId('pasteData').value&&byId('undo').disabled);
        upload('dataFile',new File(['5,4\n3,2'],'readings.csv'));
        await ready(()=>byId('matches').children.length===2&&byId('source').textContent==='readings.csv');
        clear();
        show('inspect');
        assert(document.querySelector('#inspect .ix-empty')&&!document.querySelector('.ix-panel [data-kind]'));
        const raw=new Uint8Array([0x59,0x1b,0,0,3,0,2,1]);
        upload('inspectFile',new File([raw],'readings.bin'));
        await ready(()=>document.querySelector('.ix-panel [data-kind="u32"] strong')?.textContent==='7001');
        document.querySelector('.ix-panel [data-kind="u32"]').click();
        await ready(()=>document.querySelectorAll('.ix-row .ix-sel').length===8);
        byId('inspectClear').click();
        assert(document.querySelector('#inspect .ix-empty'));
        const wide=await window.rustce('inspect',{hex:'ff ff ff ff ff ff ff ff',endian:'big',offset:0});
        assert(wide.values.u64==='18446744073709551615');
        show('diff');
        assert(!byId('before').value&&!byId('after').value&&byId('compareNow').disabled&&byId('diffResult').hidden);
        type('before','00 ff 00');type('after','ff 00 ff');byId('compareNow').click();
        await ready(()=>byId('diffTitle').textContent.includes('3'));
        clear();
        assert(!byId('before').value&&!byId('after').value&&byId('diffResult').hidden);
        show('decode');
        assert(!byId('hex').value&&!byId('fields').children.length&&byId('decodeNow').disabled&&byId('decodeResult').hidden);
        byId('import').click();
        assert(!byId('document').value);
        type('document',JSON.stringify({hex:'59 1b 00 00 03 00 02 01',endian:'little',fields:[
            {name:'ID',offset:0,type:'u32'},{name:'Line',offset:4,type:'struct',fields:[
             {name:'Qty',offset:0,type:'u16',priority:10},{name:'Flags',offset:2,type:'binary',length:2,priority:5}
            ]}
        ]}));
        byId('accept').click();
        await ready(()=>byId('values').textContent.includes('0000001000000001'));
        byId('language').click();
        assert(document.documentElement.lang==='en'&&byId('values').children.length===3);
        const qty=byId('values').querySelector('button');
        assert(qty.textContent.includes('Line / Qty'));
        qty.click();
        await ready(()=>document.querySelector('.ix-panel [data-kind="u16"] strong')?.textContent==='3'
            &&document.querySelectorAll('.ix-row .ix-sel').length===4);
        show('decode');clear();show('scan');
        assert(!byId('scanStart').hidden&&byId('scanBody').hidden&&!byId('matches').children.length);
        assert((await window.rustce('status', {})).version);
        window.ipc.postMessage('smoke-pass');
    } catch { window.ipc.postMessage('smoke-fail'); }
})();
