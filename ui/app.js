'use strict';
(() => {
const $ = id => document.getElementById(id);
const all = q => [...document.querySelectorAll(q)];
const el = (tag,text,cls) => {
    const node=document.createElement(tag);
    if(text!=null) node.textContent=text;
    if(cls) node.className=cls;
    return node;
};
const on=(id,fn,event='click')=>$(id).addEventListener(event,fn);
let english=false, page='scan', step=0, generation=0, sourceName='', exporting=false;
const t=(zh,en)=>english?en:zh;
const pages={
    scan:['数值筛选','Filter values','按数值或变化趋势筛选，持续观察选中的列。','Follow each column across snapshots to find matching values.'],
    diff:['字节对比','Byte comparison','打开本地文件或粘贴十六进制数据，定位变化的字节。','Compare two local files or pasted hex data.'],
    inspect:['字节检查器','Byte inspector','按偏移浏览字节，查看选中位置的多种数值解释。','Browse bytes and inspect the selected offset.'],
    decode:['字段解码','Decode fields','按位置和数据类型读取一段字节。','Interpret a byte sequence using offsets and data types.']
};
const rules={
    all:['全部保留','Keep all'], changed:['有变化','Changed'], unchanged:['保持不变','Unchanged'],
    increased:['增加','Increased'], decreased:['减少','Decreased'],
    same_as_first:['回到初始值','Same as initial'], different_from_first:['不同于初始值','Not initial'],
    exact:['等于','Equals'], not_equal:['不等于','Not equal'], greater:['大于','Greater than'],
    less:['小于','Less than'], between:['介于两值之间','Between'],
    increased_by:['增加指定数值','Increased by'], decreased_by:['减少指定数值','Decreased by']
};
const needsValue=op=>['exact','not_equal','greater','less','between','increased_by','decreased_by'].includes(op);
const relative=op=>['changed','unchanged','increased','decreased','increased_by','decreased_by'].includes(op);
const initialOps=['all','exact','not_equal','greater','less','between'];
let data=null, counts=[], scanResult, watch=[];
const edits=[], redos=[];
const capture=()=>({data,step,watch,sourceName,offset:scanResult?.offset||0});
function commit(action){
    if(action==='edit'){
        redos.length=0;
        edits.push(capture());
        if(edits.length>24)edits.shift();
    }else if(action==='undo'){
        redos.push(capture());
        edits.pop();
    }else if(action==='redo'){
        edits.push(capture());
        redos.pop();
    }
    $('undo').disabled=!edits.length;
    $('redo').disabled=!redos.length;
}
function restore(action){
    const old=(action==='undo'?edits:redos).at(-1);
    if(old)run(()=>scan(old.data,old.step,old.offset,old.sourceName,action,old.watch));
}
on('undo',()=>restore('undo'));
on('redo',()=>restore('redo'));
document.addEventListener('keydown',e=>{
    if(page!=='scan'||!e.ctrlKey||e.altKey||e.target.closest('input,textarea,select,dialog'))return;
    const key=e.key.toLowerCase();
    if(key!=='z'&&key!=='y')return;
    e.preventDefault();
    restore(key==='y'||e.shiftKey?'redo':'undo');
});
const operation=async(action,params)=>{
    if(typeof window.rustce!=='function') throw Error(t('请在 RustCE 桌面程序中打开。','Open this page in the RustCE desktop app.'));
    return window.rustce(action,params);
};
function message(e) {
    $('error').textContent=e?String(e.message||e):'';
    $('error').hidden=!e;
}
async function run(fn){
    message(null);
    try {await fn();} catch(e){message(e);}
}
function showRule(){
    const r=(step?data.rules[step-1]:data.baseline)||{op:'all'};
    $('op').replaceChildren();
    for(const key of step?Object.keys(rules):initialOps)$('op').add(new Option(t(...rules[key]),key));
    $('reference').replaceChildren(new Option(t('上一帧','Previous'), ''));
    for(let i=0;i<step-1;i++){
        $('reference').add(new Option(i?t('第 '+(i+1)+' 帧','Frame '+(i+1)):t('初始帧','Initial'),String(i)));
    }
    $('reference').value=r.reference!=null&&r.reference<step-1?String(r.reference):'';
    $('op').value=r.op;
    $('value').value=r.value??'';
    $('high').value=r.high??'';
    $('step').textContent=step?t('第 '+(step+1)+' 帧','Frame '+(step+1)):t('初始帧','Baseline');
    updateInputs();
}
function updateInputs(){
    const op=$('op').value, n=needsValue(op), range=op==='between';
    $('value').placeholder=range?t('下限','Min'):t('输入数值','Value');
    $('high').placeholder=t('上限','Max');
    $('value').required=n;
    $('high').required=range;
    $('value').hidden=!n;
    $('high').hidden=!range;
    $('value').parentElement.hidden=!n;
    $('referenceBox').hidden=step<2||!relative(op);
    $('hint').hidden=!$('referenceBox').hidden;
    $('hint').textContent=!step?t('选择全部保留，或按初始读数设定范围。','Keep all or filter the initial readings.'):
        op.endsWith('_first')?t('将当前值与初始帧比较，只保留此前仍匹配的列。','Compare remaining columns against the first frame.'):
        op==='all'?t('保留上一步的所有结果。','Keep all previous matches.'):
        n&&!op.endsWith('_by')?t('按当前帧的数值筛选。','Test the current value.'):
        t('比较当前帧与上一帧的数值。','Compare with the previous frame.');
}
function showChart(){
    const width=data.frames[0].length;
    $('append').disabled=counts.length>=64||(counts.length+1)*width>1000000;
    $('source').textContent=sourceName||t('已输入的数据','Entered data');
    $('source').title=$('source').textContent;
    $('dimensions').textContent=t(counts.length+' 帧 · '+width+' 列',counts.length+' frames · '+width+' columns');
    $('prev').disabled=step===0;
    $('next').disabled=step===counts.length-1;
    const plot=$('bars');
    plot.replaceChildren();
    counts.forEach((count,i)=>{
        const btn=el('button',null,'bar'+(i===step?' current':''));
        btn.setAttribute('aria-pressed',String(i===step));
        const bar=el('i');
        bar.style.height=(count/width*76)+'px';
        const r=i?data.rules[i-1]:data.baseline;
        let label=t('全部列','All columns');
        if(r) label=t(...rules[r.op])+(r.value!=null?' '+r.value:'')+(r.high!=null?' – '+r.high:'');
        if(r?.reference!=null)label+=t(' · 比第 '+(r.reference+1)+' 帧',' · vs '+(r.reference+1));
        btn.title=label;
        btn.append(el('strong',count),bar,el('span',i?t('第 '+(i+1)+' 帧','Frame '+(i+1)):t('初始帧','Baseline')),el('em',label));
        btn.addEventListener('click',()=>jump(i));
        plot.append(btn);
    });
    const current=plot.children[step];
    plot.scrollLeft=current.offsetLeft-(plot.clientWidth-current.clientWidth)/2;
    showRule();
}
function spark(history){
    const make=(tag,attrs)=>{
        const n=document.createElementNS('http://www.w3.org/2000/svg',tag);
        for(const [k,v] of Object.entries(attrs)) n.setAttribute(k,String(v));
        return n;
    };
    const lo=Math.min(...history),hi=Math.max(...history);
    const pts=history.map((v,i)=>[3+i*80/Math.max(1,history.length-1),lo===hi?12:21-(v-lo)*18/(hi-lo)]);
    const svg=make('svg',{viewBox:'0 0 86 24',class:'spark',role:'img','aria-label':history.join(', ')});
    svg.append(make('polyline',{points:pts.join(' '),stroke:'currentColor','stroke-width':1.8,fill:'none','stroke-linejoin':'round'}));
    for(const [cx,cy] of pts)svg.append(make('circle',{cx,cy,r:pts.length>12?1:2.4,fill:'currentColor'}));
    return svg;
}
function showTable(result){
    const total=counts[step], body=$('matches'), offset=result.offset||0;
    body.replaceChildren();
    $('total').textContent=total;
    const excluded=data.frames[0].length-total;
    $('summary').textContent=t('已排除 '+excluded+' 列', excluded+' excluded');
    const reference=data.rules[step-1]?.reference;
    for(const m of result.matches){
        const row=el('tr');
        for(const v of [m.index,m.label??'—',m.first,m.previous,m.current,(m.delta>0?'+':'')+m.delta]) row.append(el('td',v));
        if(reference!=null&&m.referenceDelta!=null){
            const change=(m.referenceDelta>0?'+':'')+m.referenceDelta;
            const caption=t('较第 '+(reference+1)+' 帧 ','vs frame '+(reference+1)+' ')+change;
            row.lastElementChild.append(el('span',caption,'change'));
        }
        const graph=el('td');
        graph.append(spark(m.history));row.append(graph,starCell(m.index));body.append(row);
    }
    $('empty').hidden=total>0;
    $('empty').textContent=t('没有匹配项。返回上一步或调整当前条件。','No matches. Go back or change the filter.');
    const nav=$('paging');
    nav.hidden=total<=result.matches.length;
    $('pageInfo').textContent=(offset+1)+'–'+(offset+result.matches.length)+' / '+total;
    $('pagePrev').disabled=!offset;$('pageNext').disabled=offset+result.matches.length>=total;
    showWatch(result);
}
async function scan(next=data,index=step,offset=0,name=sourceName,action=null,stars=watch){
    const request=++generation;
    const full=await operation('scan',{...next,offset:0,limit:64});
    if(request!==generation)return;
    const current=index===next.frames.length-1&&!offset?full:await operation('scan',{
        ...next,frames:next.frames.slice(0,index+1),rules:next.rules.slice(0,index),offset,limit:64
    });
    if(request!==generation)return;
    commit(data?action:null);
    data=next;step=index;counts=full.counts;sourceName=name;scanResult=current;watch=stars;
    showChart();showTable(current);syncControls();
}
const jump=i=>run(()=>scan(data,i));
on('prev',()=>jump(step-1));
on('next',()=>jump(step+1));
on('pagePrev',()=>run(()=>scan(data,step,Math.max(0,scanResult.offset-64))));
on('pageNext',()=>run(()=>scan(data,step,scanResult.offset+64)));
on('op',updateInputs,'change');
on('ruleForm',e=>{
    e.preventDefault();
    const op=$('op').value,r={op};
    if(relative(op)&&$('reference').value!=='')r.reference=Number($('reference').value);
    if(needsValue(op))r.value=$('value').valueAsNumber;
    if(op==='between')r.high=$('high').valueAsNumber;
    const next={...data,rules:[...data.rules]};
    if(step)next.rules[step-1]=r;
    else next.baseline=r;
    run(()=>scan(next,step,0,sourceName,'edit'));
},'submit');

function starCell(index){
    const cell=el('td'),btn=el('button',null,'star');
    const selected=watch.includes(index);
    btn.setAttribute('aria-pressed',String(selected));
    btn.title=(selected?t('取消观察','Remove from watch list'):t('加入观察','Watch column'))+' #'+index;
    btn.setAttribute('aria-label',btn.title);
    const ns='http://www.w3.org/2000/svg';
    const icon=document.createElementNS(ns,'svg'),use=document.createElementNS(ns,'use');
    use.setAttribute('href','#starIcon');
    icon.append(use);btn.append(icon);
    btn.addEventListener('click',()=>{
        if(!selected&&watch.length>=256){message(t('最多观察 256 列。','Watch up to 256 columns.'));return;}
        message(null);generation++;commit('edit');
        watch=selected?watch.filter(i=>i!==index):[...watch,index];
        showTable(scanResult);
    });
    cell.append(btn);
    return cell;
}
function showWatch(result){
    $('watchPanel').hidden=$('watchLink').hidden=!watch.length;
    $('watchLink').textContent=t('星标观察 ','Watching ')+watch.length;
    const table=$('watchTable');
    table.replaceChildren();
    if(!watch.length)return;
    const kept=new Set(result.indexes);
    const head=el('tr');
    head.append(el('th',t('观察','Watch')),el('th',t('名称','Label')),el('th',t('当前状态','Status')));
    for(let i=0;i<=step;i++)head.append(el('th',i?t('第 '+(i+1)+' 帧','Frame '+(i+1)):t('初始帧','Initial')));
    table.createTHead().append(head);
    const body=table.createTBody();
    for(const idx of watch){
        const row=el('tr');
        const label=data.labels?.[idx]||'#'+idx;
        row.append(starCell(idx),el('td',label),el('td',kept.has(idx)?t('已保留','Retained'):t('已排除','Excluded'),kept.has(idx)?'kept':'out'));
        for(let i=0;i<=step;i++){
            const value=data.frames[i][idx],cell=el('td',value);
            if(i){
                const previous=data.frames[i-1][idx];
                const delta=Number.isSafeInteger(value)&&Number.isSafeInteger(previous)
                    ?BigInt(value)-BigInt(previous):Number((value-previous).toPrecision(12));
                cell.append(el('span',(delta>0?'+':'')+delta,'change'));
            }
            row.append(cell);
        }
        body.append(row);
    }
    const box=table.parentElement;
    box.scrollLeft=box.scrollWidth;
}
on('watchLink',()=>$('watchPanel').scrollIntoView({block:'nearest'}));

let adding=false;
function openFrame(append){
    adding=append;
    const values=data.frames[step];
    $('frameTitle').textContent=append?t('追加一帧','Add frame'):t('编辑第 '+(step+1)+' 帧','Edit frame '+(step+1));
    $('frameTip').textContent=append?
        t('输入一行新数值，保持各列顺序不变。','Enter one row in the same column order.'):
        t('保持各列顺序不变。保存后，后续帧将重新计算。','Keep the column order. Later frames will be recalculated.');
    $('frameNumbers').value=append?'':values.join(', ');
    $('frameCount').textContent=t('需要 '+values.length+' 个数值',values.length+' values required');
    $('frameError').textContent='';
    $('saveFrame').textContent=append?t('追加并查看','Add frame'):t('保存修改','Save edits');
    $('frameDialog').showModal();
    $('frameNumbers').focus();$('frameNumbers').select();
}
on('append',()=>openFrame(true));
on('frameEdit',()=>openFrame(false));
on('cancelFrame',()=>$('frameDialog').close());
on('frameForm',async e=>{
    e.preventDefault();
    $('saveFrame').disabled=true;
    try{
        const nums=numericRow($('frameNumbers').value.replace(/^[\r\n]+|[\r\n]+$/g,''));
        if(nums.length!==data.frames[0].length)throw Error(t('列数不匹配，已输入 '+nums.length+' 个数值。','Width mismatch. Received '+nums.length+' values.'));
        const next={...data,frames:[...data.frames],rules:[...data.rules]};
        const index=adding?next.frames.length:step;
        next.frames[index]=nums;
        if(adding)next.rules.push({op:'all'});
        await scan(next,index,0,sourceName,'edit');
        $('frameDialog').close();message(null);
    }catch(error){$('frameError').textContent=String(error.message||error);}
    finally{$('saveFrame').disabled=false;}
},'submit');
function numericRow(line){
    if(/[\r\n]/.test(line))throw Error(t('请只输入一行。','Enter just one row.'));
    const cells=/[,，;\t]/.test(line)?line.split(/[,，;\t]/):line.trim().split(/\s+/);
    return cells.map(cell=>{
        if(!cell.trim()||!Number.isFinite(Number(cell)))throw Error(t('请检查空白单元格或非数字。','Check for empty or nonnumeric cells.'));
        return Number(cell);
    });
}

const diffInput=()=>({before:$('before').value,after:$('after').value});
const hexOffset=n=>'0x'+n.toString(16).toUpperCase().padStart(4,'0');
let comparison,activeRange=-1;
async function locate(offset,range){
    const {input,result}=comparison;
    const size=Math.max(result.beforeSize,result.afterSize);
    if(!Number.isSafeInteger(offset)||offset<0||offset>=Math.max(size,1)){
        throw Error(t('偏移量超出数据范围。','Offset exceeds data size.'));
    }
    const request=++generation,base=Math.floor(offset/16)*16;
    const views=await Promise.all([input.before,input.after].map((hex,i)=>operation('view',{
        hex,offset:Math.min(base,i?result.afterSize:result.beforeSize),length:256
    })));
    if(request!==generation)return;
    const {ranges}=result;
    activeRange=range??ranges.findIndex(r=>offset>=r.offset&&offset<r.offset+r.length);
    $('rangeNav').hidden=!ranges.length;
    $('rangeCount').textContent=(activeRange<0?'—':activeRange+1)+' / '+ranges.length;
    const previous=ranges.findLastIndex(r=>r.offset<offset);
    const following=ranges.findIndex(r=>r.offset>offset);
    $('rangePrev').disabled=previous<0;
    $('rangeNext').disabled=following<0;
    $('rangePrev').dataset.index=previous;
    $('rangeNext').dataset.index=following;
    for(const [i,chip] of all('#ranges button').entries()){
        chip.setAttribute('aria-pressed',String(i===activeRange));
        if(i===activeRange)$('ranges').scrollTop=chip.offsetTop;
    }
    $('go').hidden=!size;
    $('offset').value=String(offset);
    $('windowRange').textContent=hexOffset(offset)+' · '+t('显示 ','Showing ')+base+'–'+Math.min(base+255,size-1);
    $('bytes').replaceChildren();
    const rows=views.map(v=>v.rows.map(row=>row.hex.split(' ')));
    views.forEach((v,i)=>{
        $('bytes').append(el('strong',i?t('更新后','After'):t('原始','Before')));
        const pre=el('pre');
        v.rows.forEach((row,k)=>{
            pre.append(hexOffset(row.offset)+'  ');
            rows[i][k].forEach((b,j)=>{
                const changed=rows[1-i][k]?.[j]!==b;
                const byte=el(changed?'mark':'span',b,row.offset+j===offset?'cursor':'');
                byte.title=hexOffset(row.offset+j)+' · '+(row.offset+j);
                pre.append(byte,' ');
            });
            pre.append('  '+row.ascii+'\n');
        });
        if(!v.rows.length)pre.append('—');
        $('bytes').append(pre);
    });
    $('bytes').scrollTop=0;
    $('bytes').scrollLeft=0;
}
function goRange(index){
    if(comparison?.result.ranges[index])run(()=>locate(comparison.result.ranges[index].offset,index));
}
for(const id of ['rangePrev','rangeNext'])on(id,()=>goRange(Number($(id).dataset.index)));
on('go',e=>{
    e.preventDefault();
    const text=$('offset').value.trim();
    if(!/^(?:\d+|0x[0-9a-f]+)$/i.test(text)){message(t('请输入十进制数或 0x 开头的偏移量。','Enter a decimal or 0x-prefixed byte offset.'));return;}
    run(()=>locate(Number(text)));
},'submit');
async function compare(input){
    const request=++generation;
    const result=await operation('diff',input);
    if(request!==generation)return;
    comparison={input,result};syncControls();
    $('before').value=input.before;$('after').value=input.after;
    $('diffTitle').textContent=t('变化 '+result.changed+' 字节',result.changed+' changed bytes')+'  ·  '+result.beforeSize+' → '+result.afterSize+' B';
    $('ranges').replaceChildren();
    result.ranges.forEach((r,i)=>{
        const chip=el('button',hexOffset(r.offset)+' · '+r.length+' B','pill');
        chip.title=t('跳转到偏移 ','Go to offset ')+r.offset;
        chip.addEventListener('click',()=>goRange(i));
        $('ranges').append(chip);
    });
    if(result.truncated)$('ranges').append(el('p',t('仅列出前 256 段','First 256 ranges listed')));
    $('hashes').textContent='SHA-256\n'+result.beforeHash+'\n'+result.afterHash;
    await locate(result.ranges[0]?.offset??0);
}
on('diffForm',e=>{e.preventDefault();run(()=>compare(diffInput()));},'submit');

const octets=Array.from({length:256},(_,i)=>i.toString(16).padStart(2,'0').toUpperCase());
for(const button of all('[data-load]')){
    const key=button.dataset.load;
    const file=$(key+'File');
    button.addEventListener('click',()=>file.click());
    on(key,()=>{$(key+'Name').textContent='';},'input');
    file.addEventListener('change',()=>run(async()=>{
        const selected=file.files[0];
        file.value='';
        if(!selected)return;
        if(selected.size>1048576)throw Error(t('文件超过 1 MiB，请选择更小的文件。','Choose a file up to 1 MiB.'));
        const bytes=new Uint8Array(await selected.arrayBuffer());
        const lines=[];
        for(let i=0;i<bytes.length;i+=32){
            lines.push(Array.from(bytes.subarray(i,i+32),b=>octets[b]).join(' '));
        }
        $(key).value=lines.join('\n');
        $(key).dispatchEvent(new Event('input',{bubbles:true}));
        $(key+'Name').textContent=selected.name+' · '+selected.size+' B';syncControls();
    }));
}

function addField(spec={name:'',offset:0,type:'u8'}){
    const row=el('div',null,'field');
    const name=el('input'),pos=el('input'),type=el('select'),len=el('input'),priority=el('input',null,'rank'),drop=el('button','×');
    name.value=spec.name;name.required=true;name.placeholder=t('字段名','Field name');
    pos.type=len.type=priority.type='number';pos.min=0;pos.required=true;pos.value=spec.offset;
    pos.title=t('起始位置','Byte offset');
    len.min=1;len.value=spec.length??1;len.title=t('字节长度','Length');
    priority.min=0;priority.max=255;priority.placeholder='0';priority.title=t('优先级','Priority');
    priority.value=spec.priority??'';
    for(const k of ['u8','u16','u32','u64','i8','i16','i32','i64','f32','f64','bool','bytes','binary','utf8'])type.add(new Option(k,k));
    type.value=spec.type;
    const update=()=>{len.hidden=!['bytes','binary','utf8'].includes(type.value);len.disabled=len.hidden;len.required=!len.hidden;};
    type.addEventListener('change',update);update();
    drop.type='button';drop.title=t('移除字段','Remove');
    drop.addEventListener('click',()=>{row.remove();invalidateDecode();});
    row.append(name,pos,type,len,priority,drop);$('fields').append(row);
}
function record(){
    const fields=$('jsonLayout').hidden?all('#fields .field').map(row=>{
        const [name,pos,type,len,priority]=row.children;
        return {name:name.value,offset:pos.valueAsNumber,type:type.value,
            ...(len.hidden?{}:{length:len.valueAsNumber}),
            ...(priority.value===''?{}:{priority:priority.valueAsNumber})};
    }):JSON.parse($('layout').value.trim()||'[]');
    return {hex:$('hex').value,endian:$('endian').value,fields};
}
let decoded=null;
function layout(fields,advanced){
    $('plainLayout').hidden=$('add').hidden=advanced;
    $('jsonLayout').hidden=$('layout').disabled=!advanced;
    $('layoutSwitch').textContent=advanced?t('表格模式','Table view'):t('编辑 JSON','Edit JSON');
    $('fields').replaceChildren();
    if(advanced)$('layout').value=fields.length?JSON.stringify(fields,null,2):'';
    else for(const field of fields)addField(field);
}
function displayResult(input,result){
    const fields=result.preview??input.fields.map(f=>({...f,path:[f.name]}));
    $('values').replaceChildren();
    for(const f of fields){
        const label=f.path.join(' / ');
        const value=f.path.reduce((group,name)=>group[name],result.values);
        const tile=el('button',null,f.priority?'ranked':'');
        tile.append(el('span',(f.priority?'★ '+f.priority+'  ':'')+label),
            el('strong',String(value)),el('span',hexOffset(f.offset)+' · '+f.type+(f.length?' · '+f.length+' B':''),'address'));
        tile.title=t('在检查器中查看 ','Inspect ')+label;
        tile.addEventListener('click',()=>{
            if(typeof window.openInspection!=='function'||!f.length)return;
            activate('inspect');
            window.openInspection(input.hex,f.offset,f.length,input.endian);
            window.scrollTo(0,0);
        });
        $('values').append(tile);
    }
}
async function decode(input,advanced=!$('jsonLayout').hidden){
    const request=++generation;
    const result=await operation('decode',input);
    if(request!==generation)return;
    $('hex').value=input.hex;$('endian').value=input.endian;
    layout(input.fields,advanced||input.fields.some(f=>f.type==='struct'));
    decoded={input,result};displayResult(input,result);syncControls();
}
on('layoutSwitch',()=>run(async()=>{
    const input=record();
    if(!$('jsonLayout').hidden&&input.fields.some(f=>f.type==='struct')){
        throw Error(t('嵌套结构需要 JSON 模式。请保留此模式或先改为普通字段。','Nested fields need JSON mode. Flatten the layout before switching.'));
    }
    if($('jsonLayout').hidden){
        for(const element of all('#fields input'))if(!element.reportValidity())return;
        layout(input.fields,true);
    }else if(!input.fields.length)layout([],false);
    else await decode(input,false);
    syncControls();
}));
on('decodeForm',e=>{e.preventDefault();run(()=>decode(record()));},'submit');
on('add',()=>{addField();invalidateDecode();});
function invalidateDecode(){generation++;decoded=null;$('values').replaceChildren();syncControls();}
on('decodeForm',invalidateDecode,'input');
on('diffForm',()=>{
    generation++;comparison=null;syncControls();
    $('go').hidden=$('rangeNav').hidden=true;
    for(const id of ['ranges','hashes','bytes','diffTitle']) $(id).replaceChildren();
},'input');
function parse(text){
    const src=text.replace(/^\uFEFF/,'').replace(/^[\r\n]+|[\r\n]+$/g,'');
    if(src.trimStart().startsWith('{'))return JSON.parse(src);
    if(page!=='scan')throw Error(t('请粘贴此工具对应的 JSON。','Paste JSON for this tool.'));
    const frames=src.trimStart().startsWith('[')?JSON.parse(src):src.split(/\r?\n/).map(numericRow);
    return {frames,rules:frames.slice(1).map(()=>({op:'all'}))};
}
function current(){return page==='scan'?{...data,watch}:page==='diff'?diffInput():record();}
function jsonText(input){
    if(page!=='scan')return JSON.stringify(input,null,2);
    // Keep each frame on one line so that a pasted spreadsheet stays readable.
    return '{\n'+Object.entries(input).map(([key,value])=>{
        const str=key==='frames'||key==='rules'
            ?'[\n    '+value.map(item=>JSON.stringify(item)).join(',\n    ')+'\n  ]'
            :JSON.stringify(value);
        return '  '+JSON.stringify(key)+': '+str;
    }).join(',\n')+'\n}';
}
function openEditor(mode){
    exporting=mode==='export';
    $('file').accept=page==='scan'?'.json,.csv,.tsv,.txt':'.json';
    $('modalTitle').textContent=exporting?t('导出配置','Export setup'):t('编辑或导入数据','Edit or import data');
    $('guide').hidden=true;$('editor').hidden=false;
    $('instructions').textContent=exporting?t('复制这份 JSON，之后可重新导入。','Copy this JSON to reuse your setup.'):
        page==='scan'?t('直接粘贴表格，每行一帧，每列一个对象，不带表头。也可编辑下方 JSON，tolerance 表示允许的误差。','Paste numeric rows without headers. Each row is a frame. Or edit JSON below. Tolerance controls comparison precision.'):
        t('编辑下方 JSON，或打开同类型的配置文件。','Edit this JSON or open a saved setup.');
    try{$('document').value=hasInput()?jsonText(current()):'';}
    catch(e){
        if(exporting)throw e;
        $('document').value='';
    }
    $('document').readOnly=exporting;
    $('document').dataset.filename='';
    $('open').textContent=exporting?t('保存 JSON','Save JSON'):t('选择文件','Choose file');
    $('accept').textContent=exporting?t('复制内容','Copy'):t('应用数据','Apply data');
    $('modalError').textContent='';$('modal').showModal();
    $('document').focus();$('document').select();
}
on('open',()=>{
    if(!exporting){$('file').click();return;}
    const url=URL.createObjectURL(new Blob([$('document').value],{type:'application/json'}));
    const link=el('a');link.href=url;link.download='rustce-'+page+'.json';link.click();
    setTimeout(()=>URL.revokeObjectURL(url),15000);
});
on('file',async()=>{
    const f=$('file').files[0];if(!f)return;
    try{
        if(f.size>16*1024*1024)throw Error(t('文件不能超过 16 MB。','Maximum file size is 16 MB.'));
        $('document').value=await f.text();$('document').dataset.filename=f.name;$('modalError').textContent='';
    }catch(e){$('modalError').textContent=String(e);}
    $('file').value='';
},'change');
on('accept',async()=>{
    $('accept').disabled=true;
    try{
        if(exporting){
            $('document').focus();$('document').select();
            try{await navigator.clipboard.writeText($('document').value);}
            catch{throw Error(t('已选中内容，请按 Ctrl+C 复制。','Press Ctrl+C to copy the selected text.'));}
            $('accept').textContent=t('已复制','Copied');return;
        }
        const input=parse($('document').value);
        if(page==='scan'){
            await applyScan(input,$('document').dataset.filename);
        }else if(page==='diff'){
            await compare(input);$('beforeName').textContent=$('afterName').textContent='';
        }else{
            await decode(input,false);$('hexName').textContent='';
        }
        message(null);$('modal').close();
    }catch(e){$('modalError').textContent=String(e.message||e);}
    finally{$('accept').disabled=false;}
});
on('close',()=>$('modal').close());
on('edit',()=>openEditor('edit'));
on('import',()=>openEditor('edit'));
on('export',()=>run(()=>openEditor('export')));
on('help',()=>{
    $('modalTitle').textContent=t('怎样使用 RustCE','Using RustCE');
    $('guide').hidden=false;$('editor').hidden=true;
    $('guide').replaceChildren();
    for(const pair of [
        ['1. 在「数值筛选」里选择一根柱子，查看当时剩下的列。位置从 0 开始，变化量等于当前值减去上一帧的值。','1. Choose a bar to review a frame. Indexes start at zero. Change means current minus previous.'],
        ['2. 选择第二帧或后续帧，修改条件并点击「应用条件」。后续帧会跟着重算。已经排除的列不会重新加入。','2. Select a later frame and apply a rule. Later steps are recalculated. Discarded columns stay excluded.'],
        ['3. 初始帧可按读数筛选。从第三帧起，选择有变化、增加等条件时，可以改用更早的帧作为比较基准。表格变化量始终相对上一帧。','3. Filter the initial readings or choose an earlier reference for changes from frame 3 onward. Table deltas always use the previous frame.'],
        ['4. 用「追加一帧」粘贴新的一行，或用「编辑数据」粘贴多行表格。首次追加时保留上步所有结果。Ctrl+Z 撤销改动，Ctrl+Y 重做。','4. Add a frame to paste a new row, or edit data to paste a full matrix. New frames keep previous matches. Ctrl+Z undoes an edit and Ctrl+Y redoes it.'],
        ['5. 点击星标，在观察区继续查看已排除项。导出 JSON 会保存数据、条件和观察列表。','5. Star a column to track its values after exclusion. Export JSON saves data, filters and watched indexes.'],
        ['6. 对比和解码支持直接打开 1 MiB 以内的文件。点击差异段同步定位两侧字节，偏移可输入十进制或 0x 开头的十六进制。','6. Open files up to 1 MiB for comparison and decoding. Select a change range or enter a decimal or hex offset to jump on both sides.'],
        ['7. 在字段解码页添加字段或导入布局。binary 按字节显示二进制位。点击解码结果，检查器会高亮该字段占用的字节。','7. Add fields or import a layout. Binary shows the individual bits. Select a result to highlight its bytes in the inspector.']
    ])$('guide').append(el('p',t(...pair)));
    $('modal').showModal();
});
function hasInput(){
    return page==='scan'?Boolean(data||$('pasteData').value):
        page==='diff'?Boolean($('before').value||$('after').value||comparison):
        page==='decode'?Boolean($('hex').value||$('fields').children.length||!$('jsonLayout').hidden):false;
}
function syncControls(){
    $('scanStart').hidden=!!data;$('scanBody').hidden=!data;
    $('dropHint').hidden=!!$('pasteData').value;
    $('readData').disabled=!$('pasteData').value.trim();
    $('clear').hidden=!hasInput();
    $('import').hidden=page==='inspect'||(page==='scan'&&!data);
    $('export').hidden=page==='inspect'||(page==='scan'?!data:page==='diff'?!comparison:!decoded);
    $('compareNow').disabled=!($('before').value.trim()||$('beforeName').textContent)
        ||!($('after').value.trim()||$('afterName').textContent);
    $('decodeNow').disabled=!$('hex').value.trim()||!($('jsonLayout').hidden?$('fields').children.length:$('layout').value.trim());
    $('diffResult').hidden=!comparison;$('decodeResult').hidden=!decoded;
    $('layoutSwitch').textContent=$('jsonLayout').hidden?t('编辑 JSON','Edit JSON'):t('表格模式','Table view');
}
async function applyScan(input,filename=''){
    if(!Array.isArray(input.frames)||!input.frames.length)throw Error(t('至少需要一帧数据。','At least one frame is required.'));
    const {watch:stars=[],...payload}=input;
    if(!Array.isArray(stars)||stars.length>256||new Set(stars).size!==stars.length||
        stars.some(i=>!Number.isInteger(i)||i<0||i>=payload.frames[0]?.length)){
        throw Error(t('观察项应为有效且不重复的列位置，最多 256 个。','Use up to 256 distinct column indexes for watch.'));
    }
    payload.rules??=payload.frames.slice(1).map(()=>({op:'all'}));
    await scan(payload,payload.frames.length-1,0,filename,'edit',stars);
    if(data===payload)$('pasteData').value='';
}
on('pasteData',syncControls,'input');
on('readData',()=>run(()=>applyScan(parse($('pasteData').value))));
on('pickData',()=>$('dataFile').click());
async function readFile(file){
    if(!file)return;
    if(file.size>16777216)throw Error(t('文件不能超过 16 MiB。','Maximum file size is 16 MiB.'));
    const token=++generation;
    const text=await file.text();
    if(token!==generation)return;
    await applyScan(parse(text),file.name);
}
on('dataFile',()=>{
    const file=$('dataFile').files[0];$('dataFile').value='';
    run(()=>readFile(file));
},'change');
on('dropArea',e=>{e.preventDefault();$('dropArea').classList.add('drag');},'dragover');
on('dropArea',()=>$('dropArea').classList.remove('drag'),'dragleave');
on('dropArea',e=>{
    $('dropArea').classList.remove('drag');
    if(!e.dataTransfer.files.length)return;
    e.preventDefault();
    if(e.dataTransfer.files.length!==1){message(t('每次打开一个文件。','Open one file at a time.'));return;}
    run(()=>readFile(e.dataTransfer.files[0]));
},'drop');
on('clear',()=>{
    $('confirmClear').showModal();
});
on('cancelClear',()=>$('confirmClear').close());
on('doClear',()=>{
    $('confirmClear').close();generation++;message(null);
    if(page==='scan'){
        data=scanResult=null;sourceName='';step=0;watch=[];counts=[];
        edits.length=redos.length=0;
        $('undo').disabled=$('redo').disabled=true;
        for(const k of ['bars','matches','watchTable','source','dimensions','summary','total'])$(k).replaceChildren();
        for(const k of ['pasteData','frameNumbers','value','high'])$(k).value='';
        $('watchPanel').hidden=$('watchLink').hidden=true;
    }else if(page==='diff'){
        for(const key of ['before','after']){$(key).value='';$(key).dispatchEvent(new Event('input',{bubbles:true}));}
    }else if(page==='decode'){
        $('hex').value=$('layout').value='';$('hexName').textContent='';
        layout([],false);invalidateDecode();
    }
    $('document').value='';
    syncControls();
});
function activate(id){
    page=id;
    for(const key of Object.keys(pages))$(key).hidden=key!==id;
    for(const btn of all('nav button'))btn.classList.toggle('active',btn.dataset.page===id);
    const words=pages[id];$('title').textContent=t(...words);$('subtitle').textContent=t(...words.slice(2));
    generation++;message(null);syncControls();
    if(id==='inspect')window.inspectPage?.(english);
    if(id==='scan'&&data){showChart();showTable(scanResult);}
    if(id==='diff'&&comparison)run(()=>compare(diffInput()));
    if(id==='decode'&&decoded)displayResult(decoded.input,decoded.result);
}
function translate(){
    document.documentElement.lang=english?'en':'zh-CN';
    for(const node of all('[data-en]')){
        node.dataset.zh??=node.textContent;
        node.textContent=t(node.dataset.zh,node.dataset.en);
    }
    activate(page);
}
for(const btn of all('nav button'))btn.addEventListener('click',()=>activate(btn.dataset.page));
on('language',()=>{english=!english;translate();});
translate();
})();
