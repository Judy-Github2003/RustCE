'use strict';
(() => {
    const host = document.getElementById('inspect');
    const digits = Array.from({length:256},(_,i)=>i.toString(16).toUpperCase().padStart(2,'0'));
    const maxBytes=1024*1024;
    let pos=0, width=1, revision=0, fileRevision=0, endian='little', bytes=null, filename='', en=false;
    const bookmarks = new Map();
    const t = (zh,us) => en ? us : zh;
    const tag = (type, label='', css='') => {
        const node=document.createElement(type);
        node.textContent=label;
        if(css) node.className=css;
        return node;
    };
    const button=(text,fn,css='')=>{
        const b=tag('button',text,css);
        b.type='button';
        b.addEventListener('click',fn);
        return b;
    };
    const address=i=>'0x'+i.toString(16).toUpperCase().padStart(6,'0');
    const rowsize=8, page=128;
    const sizes={u8:1,i8:1,u16:2,i16:2,u32:4,i32:4,u64:8,i64:8,f32:4,f64:8,bool:1};
    let input,grid,panel,meta,name,book,marks,stats,warn,prev,next;
    const jump=(i,n=1)=>{
        if(!Number.isSafeInteger(i)||i<0||i>=bytes.length){
            warn.textContent=t('偏移量超出范围。','Offset outside the input.');
            return;
        }
        pos=i;
        width=Math.min(bytes.length-pos,n);
        render();
    };
    function render(){
        const turn=++revision;
        const start=pos-pos%page;
        name.textContent=filename||t('字段解码','Decoded fields');
        stats.textContent=bytes.length.toLocaleString()+' B';
        warn.textContent='';
        input.value=String(pos);
        meta.textContent=address(pos)+(width===1?'':' – '+address(pos+width-1))+'  ·  '+width+' B';
        grid.replaceChildren();
        const header=tag('div','','ix-row ix-header');
        header.append(tag('span',t('偏移','Offset')), ...digits.slice(0,8).map(x=>tag('span',x)),tag('span','ASCII','ix-ascii'));
        grid.append(header);
        for(let i=start;i<Math.min(bytes.length,start+page);i+=rowsize){
            const row=tag('div','','ix-row'), text=tag('span','','ix-ascii');
            row.append(tag('span',address(i),'ix-addr'));
            for(let j=i;j<i+rowsize;j++){
                if(j>=bytes.length){row.append(tag('span'));continue;}
                const active=j>=pos&&j<pos+width;
                const css=active?'ix-sel':bookmarks.has(j)?'ix-flag':'';
                const select=(e)=>{
                    if(e.shiftKey)jump(Math.min(pos,j),Math.abs(j-pos)+1);
                    else jump(j);
                    grid.focus({preventScroll:true});
                };
                const cell=button(digits[bytes[j]],select,css);
                cell.title=address(j);
                cell.tabIndex=-1;
                const char=button(bytes[j]>=32&&bytes[j]<=126?String.fromCharCode(bytes[j]):'·',select,css);
                char.tabIndex=-1;
                text.append(char);
                row.append(cell);
            }
            row.append(text);
            grid.append(row);
        }
        prev.disabled=start===0;
        next.disabled=start+page>=bytes.length;
        book.textContent=bookmarks.has(pos)?t('移除标记','Unpin'):t('标记位置','Pin byte');
        marks.replaceChildren();
        for(const [start,len] of bookmarks)marks.append(button(address(start),()=>jump(start,len)));
        panel.replaceChildren();
        // Only the eight bytes needed for the widest interpretation cross the IPC boundary.
        const hex=Array.from(bytes.subarray(pos,pos+8),v=>digits[v]).join(' ');
        window.rustce('inspect',{hex,offset:0,endian}).then(result=>{
            if(turn!==revision)return;
            panel.append(tag('div',result.bits,'ix-bits'));
            for(const [key,n] of Object.entries(sizes)){
                const ok=Object.hasOwn(result.values,key);
                const b=button('',()=>jump(pos,n));
                b.append(tag('span',key),tag('strong',ok?String(result.values[key]):'—'));
                b.disabled=!ok;
                b.dataset.kind=key;
                b.title=ok?t('高亮 '+n+' 个字节','Highlight '+n+' bytes'):result.unavailable[key];
                panel.append(b);
            }
        }).catch(e=>{if(turn===revision)warn.textContent=e.message;});
    }
    function clearFile(){
        ++fileRevision;
        bytes=null;
        filename='';
        pos=0;width=1;endian='little';
        bookmarks.clear();
        window.inspectPage(en);
    }
    async function readFile(files){
        const ticket=++fileRevision;
        if(!files?.length)return;
        if(files.length!==1){
            warn.textContent=t('请一次打开一个文件。','Choose one file at a time.');
            return;
        }
        const file=files[0];
        if(!file.size || file.size>maxBytes){
            warn.textContent=t('请选择 1 字节至 1 MiB 的文件。','Pick a file between 1 byte and 1 MiB.');
            return;
        }
        try{
            const buf=new Uint8Array(await file.arrayBuffer());
            if(ticket!==fileRevision)return;
            if(buf.length!==file.size)throw Error('Size changed');
            bytes=buf;filename=file.name;
            pos=0;width=1;
            bookmarks.clear();
            window.inspectPage(en);
        }catch{
            if(ticket===fileRevision)warn.textContent=t('未能读取文件。','Unable to read file.');
        }
    }
    host.addEventListener('dragover',event=>{
        event.preventDefault();
        if(!event.dataTransfer?.types.includes('Files'))return;
        host.classList.add('ix-drag');
        event.dataTransfer.dropEffect='copy';
    });
    host.addEventListener('dragleave',event=>{
        if(!host.contains(event.relatedTarget))host.classList.remove('ix-drag');
    });
    host.addEventListener('drop',event=>{
        event.preventDefault();
        host.classList.remove('ix-drag');
        readFile(event.dataTransfer?.files);
    });
    function emptyState(open){
        const card=tag('div','','card ix-empty');
        const ns='http://www.w3.org/2000/svg';
        const icon=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
        icon.setAttribute('viewBox','0 0 24 24');
        icon.setAttribute('aria-hidden','true');
        path.setAttribute('d','M3 18V5a1 1 0 0 1 1-1h5l3 3h8a1 1 0 0 1 1 1v2H7l-4 9h15l4-9h-2');
        icon.append(path);
        card.append(icon,tag('h2',t('拖入文件查看字节','Drop a file to inspect its bytes')),
            tag('p',t('一次打开一个本地文件，大小为 1 字节至 1 MiB。','Open one local file, from 1 byte to 1 MiB.')),
            button(t('打开本地文件','Open local file'),()=>open.click(),'primary'),warn);
        host.append(card);
    }
    window.openInspection=(hex,offset,length,order)=>{
        if(typeof hex!=='string')return;
        const clean=hex.replace(/\s+/g,'');
        if(!clean.length || clean.length>maxBytes*2 || clean.length%2 || /[^a-f0-9]/i.test(clean))return;
        if(!Number.isSafeInteger(offset) || offset<0 || !Number.isSafeInteger(length) ||
            length<1 || offset+length>clean.length/2 || !['little','big'].includes(order))return;
        ++fileRevision;
        bytes=Uint8Array.from(clean.match(/../g),x=>parseInt(x,16));
        filename='';
        pos=offset;width=length;endian=order;
        bookmarks.clear();
        if(!host.hidden)window.inspectPage(en);
    };
    window.inspectPage=english=>{
        ++revision;
        en=english;
        host.replaceChildren();
        host.classList.remove('ix-drag');
        const open=tag('input');
        open.id='inspectFile';
        open.type='file';
        open.hidden=true;
        open.addEventListener('change',()=>{
            const selection=Array.from(open.files);
            open.value='';
            readFile(selection);
        });
        host.append(open);
        warn=tag('p','','ix-warn');warn.setAttribute('role','alert');
        if(!bytes){
            input=grid=panel=meta=name=book=marks=stats=prev=next=null;
            emptyState(open);
            return;
        }
        const controls=tag('div','','card ix-top');
        name=tag('strong');
        stats=tag('span');
        input=tag('input');input.setAttribute('aria-label',t('偏移量','Offset'));
        const go=()=>{
            const x=input.value.trim();
            jump(/^(?:\d+|0x[0-9a-f]+)$/i.test(x)?Number(x):NaN);
        };
        input.onkeydown=e=>{if(e.key==='Enter')go();};
        const clear=button(t('清空','Clear'),clearFile);
        clear.id='inspectClear';
        controls.append(name,stats,button(t('打开文件','Open file'),()=>open.click(),'primary'),clear,
            tag('span',t('偏移','Offset')),input,button(t('跳转','Go'),go));
        const body=tag('div','','ix-wrap'),left=tag('div','','card ix-left'),right=tag('div','','card ix-right');
        const toolbar=tag('div','','ix-tools');
        prev=button('←',()=>jump(pos-pos%page-page));next=button('→',()=>jump(pos-pos%page+page));
        prev.title=t('上一页','Previous page');next.title=t('下一页','Next page');
        book=button('',()=>{if(!bookmarks.delete(pos))bookmarks.set(pos,width);render();});
        meta=tag('strong');toolbar.append(prev,next,meta,book);
        grid=tag('div','','ix-grid');grid.tabIndex=0;
        grid.onkeydown=e=>{
            const delta={ArrowLeft:-1,ArrowRight:1,ArrowUp:-rowsize,ArrowDown:rowsize,PageDown:page,PageUp:-page}[e.key];
            if(!delta)return;
            e.preventDefault();jump(Math.min(bytes.length-1,Math.max(0,pos+delta)));
        };
        marks=tag('div','','ix-marks');
        left.append(toolbar,grid,marks,tag('p',t('方向键移动，按住 Shift 点选范围。标记仅保留在当前文件。','Use arrows to move. Shift-click for a range. Pins last until you change files.')));
        const order=tag('select');order.setAttribute('aria-label',t('字节序','Byte order'));
        order.add(new Option(t('小端序','Little endian'),'little'));order.add(new Option(t('大端序','Big endian'),'big'));
        order.value=endian;order.onchange=()=>{endian=order.value;render();};
        panel=tag('div','','ix-panel');
        right.append(tag('h2',t('从选中位置读数','At selection')),order,panel,tag('p',t('点选数据类型，高亮对应字节。','Select a type to highlight its bytes.')));
        body.append(left,right);host.append(controls,warn,body);render();
    };
})();
