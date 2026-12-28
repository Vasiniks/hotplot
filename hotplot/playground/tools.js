// The editor's tools: completing words, explaining calls, finding and renaming, values beside the lines, speed, recording, pasting from Desmos.
// Uses code, calc, words, places, graph, row, size, go, paint, post, changed of page.html.
const TOKEN=/#.*$|"(?:[^"\\]|\\.)*"?|[^\s\d\W]\w*|[^\x00-\x7f\s]\w*|\d+(?:\.\d+)?|./gm;
const DEFINED=/^( *)(?:draw +)?(?:var +|fcn +|action +|(?:num|number|numbers|list|point|points|color|colors|shape|shapes|part) +(?=[^\n=]*=))?([^\s\d\W]\w*|[^\x00-\x7f\s]\w*) *(\([^()\n]*\))? *(=(?!=)|$)/gm;
const own=()=>{const m=new Map();for(const d of full().matchAll(DEFINED))if((d[4]||/^ *action /.test(d[0]))&&!m.has(d[2]))m.set(d[2],{at:d.index+d[0].indexOf(d[2]),call:d[3]||'',depth:d[1].length});for(const d of full().matchAll(HEADS))m.set(d[3],{at:d.index+d[0].indexOf(d[3],d[1].length+d[2].length),call:d[4]||'',depth:d[1].length});return m};
const wordAt=at=>{const v=code.value;let a=at,b=at;while(a&&/[\w\u0370-\u03ff]/.test(v[a-1]))a--;while(b<v.length&&/[\w\u0370-\u03ff]/.test(v[b]))b++;return{a,b,text:v.slice(a,b)}};
// every place of a name, not in comments and texts (but in ${name} of a text)
const uses=(name,text=full())=>{const out=[];for(const m of text.matchAll(TOKEN)){if(m[0]===name)out.push(m.index);
else if(m[0][0]==='"')for(const h of m[0].matchAll(/\$\{([^}]*)\}/g))for(const n of h[1].matchAll(TOKEN))if(n[0]===name)out.push(m.index+h.index+2+n.index)}return out};
const write=(a,b,t)=>{code.focus();code.setSelectionRange(a,b);document.execCommand(t?'insertText':'delete',false,t)};      // so Ctrl+Z takes it back
const said=t=>{$('saved').textContent=t};

// ---- folding. What is folded is one character; folds knows the text it stands for: the lines under a block (they begin with the line break), or most of
// a long list. A character's lines never change,
// so undo, copies and moved lines stay right. full() is the program with everything open: what is compiled, saved and searched.
const folds=new Map(),MARK=/[\uE000-\uF8FF]/g;let folding=false;
const expand=t=>t.replace(MARK,c=>folds.has(c)?expand(folds.get(c)):c),full=()=>expand(code.value),lines=t=>expand(t).split('\n').length;
const mark_=t=>{for(const[c,x]of folds)if(x===t)return c;let n=0xE000;while(folds.has(String.fromCharCode(n)))n++;if(n>0xF8FF)return t;const c=String.fromCharCode(n);folds.set(c,t);return c};
const isBlock=c=>folds.get(c)?.[0]==='\n',openBlocks=t=>t.replace(MARK,c=>isBlock(c)?openBlocks(folds.get(c)):c),headOf=l=>l.replace(MARK,c=>isBlock(c)?'':folds.has(c)?expand(folds.get(c)):c).trim();
// [1, 2, 3, 4 ... 11] -> [1, 2, 3, *]: lists of more than ten show their first three
const LONG=10,longLists=t=>{const out=[],open=[];for(const m of t.matchAll(/#.*$|"(?:[^"\\]|\\.)*"?|[()\[\],]|[\uE000-\uF8FF]/gm)){const c=m[0],top=open.at(-1);if(c==='['||c==='(')open.push({c,at:m.index,commas:[]});else if(c===','&&top)top.commas.push(m.index);else if(folds.has(c)&&top)top.done=true;
else if(c===']'||c===')'){const o=open.pop();if(o?.c==='['&&c===']'&&!o.done&&o.commas.length>=LONG){while(out.length&&out.at(-1)[0]>o.at)out.pop();out.push([o.commas[2]+1,m.index,o.commas.length+1])}}}return out};
const foldLists=t=>{for(const[a,b]of longLists(t).reverse()){const gap=t.slice(a,b).match(/^ */)[0].length;t=t.slice(0,a+gap)+mark_(t.slice(a+gap,b))+t.slice(b)}return t};
const arrange=(t,heads)=>foldText(foldLists(t),heads);
const lineNumbers=L=>{const out=[1];for(const l of L)out.push(out.at(-1)+lines(l));return out};         // of every line you see, and one past the last
const shownLines=()=>{const row=[],own=[];code.value.split('\n').forEach((l,i)=>{for(let k=lines(l),j=0;j<k;j++){row.push(i);own.push(!j)}});return{row,own}};
const deep=l=>l.search(/\S/);
// the last line that belongs to line i, or i when nothing stands under it
const lastUnder=(L,i)=>{const d=deep(L[i]);let to=i;if(d<0||/^ *#/.test(L[i]))return i;for(let j=i+1;j<L.length;j++){const e=deep(L[j]);if(e>=0&&e<=d)break;if(e>d)to=j}return to};
const foldText=(text,heads)=>{if(!heads.size)return text;const L=text.split('\n');for(let i=L.length-1;i>=0;i--){const to=lastUnder(L,i);if(to>i&&heads.has(headOf(L[i]))){const under=L.splice(i+1,to-i).join('\n');L[i]+=mark_('\n'+under)}}return L.join('\n')};
const foldedHeads=()=>{const out=new Set(),look=t=>t.split('\n').forEach(l=>{for(const c of l.match(MARK)||[])if(isBlock(c)){out.add(headOf(l));look(folds.get(c).slice(1))}});look(code.value);return out};
const keepFolds=()=>{const h=[...foldedHeads()];h.length?localStorage['hotplotFolds '+name]=JSON.stringify(h):delete localStorage['hotplotFolds '+name]},keptFolds=n=>{try{return new Set(JSON.parse(localStorage['hotplotFolds '+n]||'[]'))}catch{return new Set()}};
const quietly=f=>{const E=$('edit'),top=E.scrollTop,left=E.scrollLeft;folding=true;try{f()}finally{folding=false}E.scrollTop=top;E.scrollLeft=left;shut();keepFolds()};
const lineStart=(L,i)=>L.slice(0,i).join('\n').length+(i?1:0);
const openAt=p=>quietly(()=>{const s=code.selectionStart,t=folds.get(code.value[p]);write(p,p+1,t);const k=s>p?isBlock(code.value[p])?p:s+t.length-1:s;code.setSelectionRange(Math.min(k,code.value.length),Math.min(k,code.value.length))});
const toggle=(i,want)=>{const L=code.value.split('\n'),l=L[i]||'',c=[...l].find(isBlock),a=lineStart(L,i),s=code.selectionStart;if(c)return want==='fold'?undefined:openAt(a+l.indexOf(c));
const to=lastUnder(L,i),inner=l.search(MARK);if(to===i||want==='open'){if(inner>=0)return want==='fold'?undefined:openAt(a+inner);if(want==='open')return;const t=foldLists(l);if(t!==l)quietly(()=>{write(a,a+l.length,t);code.setSelectionRange(a,a)});return}
const p=a+l.length,end=lineStart(L,to)+L[to].length,far=longLists(code.value.slice(a,end)).filter(x=>x[0]<=l.length&&x[1]>l.length);      // a long list over several lines: only it
if(far.length){const t=foldLists(code.value.slice(a,a+far[0][1]+1));return quietly(()=>{write(a,a+far[0][1]+1,t);code.setSelectionRange(a,a)})}
quietly(()=>{write(p,end,mark_(code.value.slice(p,end)));const k=s<=p?s:s<=end?p:s-(end-p)+1;code.setSelectionRange(k,k)})};
// where a place of the whole program stands in what you see; folds around it are opened
const reveal=at=>{for(;;){const v=code.value;let left=at,i=0,shut_=-1;for(;i<v.length;i++){const n=folds.has(v[i])?expand(folds.get(v[i])).length:1;if(left<n){if(folds.has(v[i])&&(left||!isBlock(v[i])))shut_=i;break}left-=n}if(shut_<0)return i;openAt(shut_)}};
const foldSigns=L=>{$('folds').textContent=L.map((l,i)=>[...l].some(isBlock)?'▸':lastUnder(L,i)>i?'▾':MARK.test(l)?(MARK.lastIndex=0,'▸'):longLists(l).length?'▾':'').join('\n');const any=[...folds.keys()].some(c=>isBlock(c)&&code.value.includes(c));$('foldAll').textContent=any?'Open all':'Fold all'};
$('folds').onclick=e=>toggle(Math.floor((e.clientY-$('folds').getBoundingClientRect().top-10)/row()));
$('foldAll').onclick=()=>{const v=code.value,open_=openBlocks(v),at=expand(v.slice(0,code.selectionStart)).length,t=open_===v?(w=>foldText(w,new Set(w.split('\n').map(headOf))))(foldLists(v)):open_;
quietly(()=>{write(0,v.length,t);if(open_!==v){const k=reveal(at);code.setSelectionRange(k,k)}else code.setSelectionRange(0,0)});if(open_===v)$('edit').scrollTop=0;$('edit').scrollLeft=0};
for(const kind of['copy','cut'])code.addEventListener(kind,e=>{const s=code.value.slice(code.selectionStart,code.selectionEnd);if(expand(s)===s)return;e.preventDefault();e.clipboardData.setData('text/plain',expand(s));if(kind==='cut')document.execCommand('delete')});
code.addEventListener('click',e=>{for(const x of document.querySelectorAll('#pre .fold,#pre .more')){const r=x.getBoundingClientRect();if(e.clientX>=r.left-2&&e.clientX<=r.right+2&&e.clientY>=r.top&&e.clientY<=r.bottom){let n=+x.dataset.nth,p=-1;for(const c of code.value.matchAll(MARK))if(folds.has(c[0])&&!n--){p=c.index;break}if(p>=0)openAt(p);return}}});
// a click on the name of a block folds or opens it (a double click selects the word, as everywhere)
let pressed=null,waits=0;code.addEventListener('pointerdown',e=>{pressed=[e.clientX,e.clientY];clearTimeout(waits)});code.addEventListener('keydown',()=>clearTimeout(waits));
code.addEventListener('click',e=>{clearTimeout(waits);if(e.ctrlKey||e.metaKey||e.shiftKey||e.altKey||e.detail>1||!pressed||Math.hypot(e.clientX-pressed[0],e.clientY-pressed[1])>4)return;const L=code.value.split('\n'),r=code.getBoundingClientRect(),i=Math.floor((e.clientY-r.top-10)/row()),k=(e.clientX-r.left-6)/unit(),l=L[i];if(!l)return;
const m=l.match(/^( *)((?:folder +)?"(?:[^"\\]|\\.)*"|(?:(?:num|number|numbers|list|point|points|color|colors|shape|shapes|part) +|action +|var +|fcn +|draw +|every +)?(?:[^\s\d\W]|[^\x00-\x7f])\w*)/);if(!m||k<m[1].length||k>m[0].length||!isBlock(l.at(-1))&&lastUnder(L,i)===i)return;waits=setTimeout(()=>{if(code.value.split('\n')[i]===l)toggle(i)},260)});
// typing never comes behind or into a folded block
code.addEventListener('beforeinput',e=>{const s=code.selectionStart,v=code.value;if(folding||s!==code.selectionEnd)return;if(/^insert(Text|FromPaste|Composition)/.test(e.inputType)&&isBlock(v[s-1])&&!/^\n/.test(e.data||''))code.setSelectionRange(s-1,s-1);
if(e.inputType==='deleteContentBackward'&&folds.has(v[s-1])||e.inputType==='deleteContentForward'&&folds.has(v[s])){e.preventDefault();openAt(e.inputType==='deleteContentBackward'?s-1:s)}});

// ---- completing and explaining
const box=document.createElement('div');box.id='box';box.hidden=true;box.setAttribute('role','listbox');$('pad').append(box);
let choices=[],chosen=0;
const inside=at=>{const v=code.value,l=v.slice(v.lastIndexOf('\n',at-1)+1,at).replace(/"(?:[^"\\]|\\.)*"/g,m=>' '.repeat(m.length));return /["#]/.test(l)?null:l};
const place=()=>{const s=code.selectionStart,v=code.value,l=v.slice(v.lastIndexOf('\n',s-1)+1,s),n=v.slice(0,s).split('\n').length;box.style.left=6+l.length*unit()+'px';box.style.top=10+n*row()+2+'px'};
let wide=null;const unit=()=>{if(wide?.size!==size){const c=document.createElement('canvas').getContext('2d');c.font=getComputedStyle(code).font;wide={size,w:c.measureText('0'.repeat(100)).width/100}}return wide.w};
const shut=()=>{box.hidden=true;choices=[]};
const call=l=>{let d=0,n=0;for(let i=l.length-1;i>=0;i--){const c=l[i];if(')]'.includes(c))d++;else if('(['.includes(c)){if(d)d--;else{const m=c==='('&&l.slice(0,i).match(/([^\s\d\W]\w*|[^\x00-\x7f\s]\w*)$/);return m?{name:m[1],n}:null}}else if(c===','&&!d)n++}return null};
function suggest(){const s=code.selectionStart,l=s===code.selectionEnd?inside(s):null;if(l===null)return shut();
const w=wordAt(s),typed=code.value.slice(w.a,s),mine=own(),low=typed.toLowerCase();box.replaceChildren();choices=[];
if(typed.length>1&&w.b===s&&!/\d/.test(typed[0])&&!/\\\w*$/.test(l)){const add=(t,kind,more='')=>{if(t!==typed&&t.toLowerCase().startsWith(low)&&!choices.some(c=>c.t===t))choices.push({t,kind,more})};
if(/^ *\w+$/.test(l)&&/^ +/.test(l))words.options.forEach(o=>add(o,'option'));mine.forEach((d,n)=>add(n,d.call?'your function':'yours',d.call));words.desmos.forEach(n=>add(n,'Desmos'));words.hidden.forEach(n=>add(n,'hidden',' '+words.about[n]));
choices=choices.slice(0,8);chosen=0;choices.forEach((c,i)=>{const d=document.createElement('div');d.setAttribute('role','option');d.append(Object.assign(document.createElement('b'),{textContent:c.t}),Object.assign(document.createElement('span'),{textContent:`${c.more}  ${c.kind}`}));d.onpointerdown=e=>{e.preventDefault();chosen=i;take()};box.append(d)})}
if(!choices.length){const c=call(l),d=c&&mine.get(c.name),know=c&&words.cards[c.name],about=know&&know.kind!=='word'&&`${know.template}   ${know.text}`;if(d?.call||about){const p=document.createElement('div');p.className='call';if(d?.call){p.append(c.name+'(');d.call.slice(1,-1).split(',').forEach((x,i)=>{if(i)p.append(', ');p.append(i===c.n?Object.assign(document.createElement('b'),{textContent:x.trim()}):x.trim())});p.append(')')}else p.append(about);box.append(p)}}
box.hidden=!box.childNodes.length;if(!box.hidden){place();mark()}}
const mark=()=>[...box.children].forEach((d,i)=>{d.classList.toggle('on',!!choices.length&&i===chosen);if(choices.length)d.setAttribute('aria-selected',i===chosen)});
const take=()=>{const c=choices[chosen],w=wordAt(code.selectionStart);shut();write(w.a,w.b,c.t);if(c.kind==='option'){document.execCommand('insertText',false,': ')}shut()};
code.addEventListener('input',e=>{if(folding)return shut();if(e.inputType==='insertText'||/^delete/.test(e.inputType))suggest();else shut()});code.addEventListener('blur',shut);code.addEventListener('pointerdown',shut);

// ---- find, replace, rename, go to
const bar=$('find'),what=$('what'),by=$('by');let renaming=false;
const openFind=(rename,text)=>{renaming=rename;bar.hidden=false;$('whole').hidden=rename;what.readOnly=rename;$('swap').textContent=rename?'Rename':'Replace all';if(text)what.value=text;by.value=rename?text:'';by.placeholder=rename?'New name':'Replace by';(rename?by:what).focus();(rename?by:what).select();count()};
const hits=(v=full())=>{const q=what.value;if(!q)return[];if(renaming)return uses(q,v);const out=[],letter=c=>!!c&&/[\w\u0370-\u03ff]/.test(c);for(let i=v.indexOf(q);i>=0;i=v.indexOf(q,i+q.length))if(!$('words').checked||!letter(v[i-1])&&!letter(v[i+q.length]))out.push(i);return out};
const count=()=>{const n=hits().length;$('found').textContent=what.value?`${n} ${n===1?'place':'places'}`:''};
const next=back=>{const h=hits();if(!h.length)return;const s=expand(code.value.slice(0,code.selectionStart)).length,i=back?h.findLast(x=>x<s)??h.at(-1):h.find(x=>x>s)??h[0];go(lines(full().slice(0,i)));const p=reveal(i);code.setSelectionRange(p,p+what.value.length)};
const swap=()=>{const h=hits(),q=what.value,t=by.value.trim();if(!h.length)return said('Not found');if(renaming){if(!/^(?:[A-Za-z]|[\u0370-\u03ff])\w*$/.test(t))return said('A name is letters and digits, starting with a letter');if(t!==q&&(own().has(t)||uses(t).length))return said(`${t} is already used`)}
const at=code.selectionStart,each=x=>{for(const i of hits(x).reverse())x=x.slice(0,i)+(renaming?t:by.value)+x.slice(i+q.length);return x.replace(MARK,c=>mark_(each(folds.get(c))))},v=each(code.value);const top=$('edit').scrollTop;write(0,code.value.length,v);code.setSelectionRange(at,at);$('edit').scrollTop=top;said(`${renaming?'Renamed':'Replaced'} in ${h.length} ${h.length===1?'place':'places'}`);if(renaming)bar.hidden=true;else{count();by.focus()}};
what.oninput=count;$('words').onchange=count;$('next').onclick=()=>next(false);$('prev').onclick=()=>next(true);$('swap').onclick=swap;$('shut').onclick=()=>{bar.hidden=true;code.focus()};
bar.addEventListener('keydown',e=>{if(e.key==='Escape'){bar.hidden=true;code.focus()}else if(e.key==='Enter'){e.preventDefault();if(e.target===by)swap();else if(e.target===what)next(e.shiftKey)}});
const goTo=at=>{const w=wordAt(at).text,k=lookUp(at);if(k?.line)return showMe(k);return said(words.about[w]?`${w}: ${words.about[w]}`:words.desmos.includes(w)?`${w} is one of Desmos’s own functions`:w?`${w} is not defined here`:'')};
code.addEventListener('click',e=>{if(e.ctrlKey||e.metaKey)goTo(code.selectionStart)});
// before page.html's own keys
document.addEventListener('keydown',e=>{const ctrl=e.ctrlKey||e.metaKey,k=e.key.toLowerCase(),here=document.activeElement===code;
if(ctrl&&!e.altKey&&(k==='f'||k==='h')){e.preventDefault();const s=code.value.slice(code.selectionStart,code.selectionEnd);return openFind(false,/\n/.test(s)?'':s)}
if(!here)return;const stop=()=>{e.preventDefault();e.stopPropagation()};
if(!box.hidden&&choices.length&&!ctrl){if(e.key==='ArrowDown'||e.key==='ArrowUp'){stop();chosen=(chosen+(e.key==='ArrowDown'?1:choices.length-1))%choices.length;return mark()}if(e.key==='Tab'&&!e.shiftKey){stop();return take()}}
if(e.key==='Escape'&&!box.hidden){stop();return shut()}
if(e.key==='Escape'&&!bar.hidden){stop();bar.hidden=true;return}
if(/^(Arrow|Home|End|Page|Enter)/.test(e.key))shut();
if(ctrl&&e.shiftKey&&(e.code==='BracketLeft'||e.code==='BracketRight')){stop();const L=code.value.split('\n');let i=code.value.slice(0,code.selectionStart).split('\n').length-1;if(e.code==='BracketLeft'){if(lastUnder(L,i)===i&&!L[i].match(MARK)){const d=deep(L[i])<0?1e9:deep(L[i]);while(i>0&&(deep(L[i])<0||deep(L[i])>=d))i--}toggle(i,'fold')}else toggle(i,'open');return}
if(e.key==='Enter'&&!ctrl&&code.selectionStart===code.selectionEnd){const v=code.value,s=code.selectionStart,a=v.lastIndexOf('\n',s-1)+1,b=v.indexOf('\n',s),end=b<0?v.length:b,l=v.slice(a,end);if(isBlock(l.at(-1))&&s>=end-1){stop();return write(end,end,'\n'+l.match(/^ */)[0])}}
if(e.key==='Tab'){const v=code.value,a=v.lastIndexOf('\n',code.selectionStart-1)+1,b=v.indexOf('\n',code.selectionEnd),end=b<0?v.length:b,l=v.slice(a,end),t=openBlocks(l);if(t!==l){quietly(()=>{write(a,end,t);code.setSelectionRange(a,a+t.length)})}}
if(e.key==='F12'){stop();return goTo(code.selectionStart)}
if(e.key==='F2'){stop();const w=wordAt(code.selectionStart).text;return own().has(w)||uses(w).length&&!words.desmos.includes(w)&&w?openFind(true,w):said('Put the cursor on one of your names first')}
const v=code.value,s=code.selectionStart,z=code.selectionEnd,a=v.lastIndexOf('\n',s-1)+1,to=v.indexOf('\n',z>s&&v[z-1]==='\n'?z-1:z),b=to<0?v.length:to,rows=v.slice(a,b);
if(ctrl&&!e.altKey&&(k==='d'||k==='q')){stop();write(b,b,'\n'+rows);const n=b+1-a;return code.setSelectionRange(s+n,z+n)}
if(ctrl&&e.key==='/'){stop();const L=expand(rows).split('\n'),some=L.filter(l=>l.trim()),off=some.length&&some.every(l=>/^ *#(?!#)/.test(l)),in_=Math.min(...some.map(l=>l.search(/\S/)));if(!some.length)return;const t=L.map(l=>!l.trim()?l:off?l.replace(/^( *)# ?/,'$1'):l.slice(0,in_)+'# '+l.slice(in_)).join('\n');write(a,b,t);return code.setSelectionRange(a,a+t.length)}
if(e.altKey&&!ctrl&&(e.key==='ArrowUp'||e.key==='ArrowDown')){stop();if(e.key==='ArrowUp'?!a:b===v.length)return;if(e.key==='ArrowUp'){const p=v.lastIndexOf('\n',a-2)+1,over=v.slice(p,a-1);write(p,b,rows+'\n'+over);code.setSelectionRange(p+s-a,p+z-a)}else{const q=v.indexOf('\n',b+1),end=q<0?v.length:q,under=v.slice(b+1,end);write(a,end,under+'\n'+rows);code.setSelectionRange(s+under.length+1,z+under.length+1)}}},true);

// ---- values beside the lines
let values=localStorage.hotplotValues!=='no',helpers=new Map(),later=0;
const short=x=>typeof x!=='number'?String(x):Number.isNaN(x)?'undefined':Math.abs(x)===Infinity?(x<0?'-∞':'∞'):String(+x.toPrecision(6));
const saying=v=>Array.isArray(v)?`[${v.slice(0,6).map(short).join(', ')}${v.length>6?`, … ${v.length} in all`:''}]`:short(v);
const forget=()=>{for(const h of helpers.values())h.forEach(x=>x.unobserveAll?.());helpers.clear()};
const point=e=>{const n=e.latex.match(/^([^=\\(]+|\\[A-Za-z]+(?:_\{\w+\})?)=/)?.[1];if(!n)return'';if(!helpers.has(e.id)){if(helpers.size>=40)return'';helpers.set(e.id,['x','y'].map(c=>calc.HelperExpression({latex:`${n}.${c}`})))}
const [x,y]=helpers.get(e.id);if(x.listValue&&y.listValue)return`${x.listValue.length} points`;return Number.isFinite(x.numericValue)&&Number.isFinite(y.numericValue)?`(${short(x.numericValue)}, ${short(y.numericValue)})`:''};
function beside(){clearTimeout(later);later=0;const L=full().split('\n'),spots=$('pre').querySelectorAll('.val');if(!values||!graph||bad.size||places.of!==L.length)return spots.forEach(s=>s.textContent='');
const list=graph.expressions.list,a=calc.expressionAnalysis;spots.forEach(s=>{const n=+s.dataset.line,p=places[n],e=p&&list[p[0]-1];let t='';if(e?.type==='expression'&&e.latex&&p[0]===p[1]){const x=a[e.id],v=x?.evaluation?.value;if(x?.isError)t=x.errorMessage;else if(v!==undefined&&v!==null){t='= '+saying(v);if(typeof v==='number'&&/^ *(?:var +)?[^=(]*= *-?[\d.]+ *$/.test(L[n-1])&&short(v)===L[n-1].split('=')[1].trim())t=''}else if(/^ *[^=("]+=(?!=)/.test(L[n-1])&&!/->/.test(L[n-1])&&!x?.isInequality){const q=point(e);if(q&&!L[n-1].endsWith('= '+q))t='= '+q}}
if(s.textContent!==t)s.textContent=t})}
const soon=()=>{if(!later)later=setTimeout(beside,200)};calc.observe('expressionAnalysis',soon);
$('values').onclick=()=>{values=!values;localStorage.hotplotValues=values?'yes':'no';$('values').setAttribute('aria-pressed',values);beside()};$('values').setAttribute('aria-pressed',values);

// ---- how fast it runs
const fast={gaps:[],last:0,work:0,since:performance.now(),timer:0};
{const c=calc.controller,d=c?.dispatch;if(d)c.dispatch=function(a){const t=performance.now(),r=d.apply(this,arguments),n=performance.now();fast.work+=n-t;if(a?.type==='on-evaluator-changes'){if(fast.last)fast.gaps.push(n-fast.last);fast.last=n}return r}}
const tellSpeed=()=>{const n=performance.now(),g=fast.gaps.sort((a,b)=>a-b),w=n-fast.since,busy=Math.round(fast.work/w*100);$('speed').textContent=(g.length>2?`${g[g.length>>1].toFixed(0)} ms per update, slowest ${g.at(-1).toFixed(0)} ms, ${Math.round(g.length/w*1000)} a second`:'At rest: nothing changes')+`; Desmos keeps the page ${busy}% busy`;Object.assign(fast,{gaps:[],work:0,since:n})};
$('fast').onclick=()=>{const on=$('speed').hidden;$('speed').hidden=!on;$('fast').setAttribute('aria-pressed',on);clearInterval(fast.timer);if(on){Object.assign(fast,{gaps:[],work:0,since:performance.now(),last:0});$('speed').textContent='Measuring …';fast.timer=setInterval(tellSpeed,1000)}};

// ---- a video of the graph
let film=null;$('film').onclick=()=>{if(film)return film.stop();const c=$('graph').querySelector('canvas.dcg-graph-inner');try{const kind=['video/mp4;codecs=avc1.42E01E','video/webm;codecs=vp9','video/webm'].find(k=>MediaRecorder.isTypeSupported(k)),rec=new MediaRecorder(c.captureStream(60),{mimeType:kind,videoBitsPerSecond:12e6}),got=[];
rec.ondataavailable=e=>got.push(e.data);rec.onstop=()=>{film=null;$('film').textContent='Record';$('film').classList.remove('on');rec.stream.getTracks().forEach(t=>t.stop());const a=document.createElement('a'),u=URL.createObjectURL(new Blob(got,{type:kind.split(';')[0]}));a.href=u;a.download=`${name}.${kind.includes('mp4')?'mp4':'webm'}`;a.click();setTimeout(()=>URL.revokeObjectURL(u),9000);said(`Saved ${a.download} in your downloads`)};
rec.start(500);film=rec;$('film').textContent='Stop recording';$('film').classList.add('on')}catch(e){said('This graph can’t be recorded: '+e.message)}};

// ---- formulas copied from Desmos become Hotplot
code.addEventListener('paste',async e=>{const t=e.clipboardData?.getData('text/plain')||'';if(!/\\left|\\frac|\\operatorname|\\cdot|\\right|_\{\w+\}|\\to\b/.test(t)||inside(code.selectionStart)===null)return;e.preventDefault();const s=code.selectionStart,z=code.selectionEnd,v=code.value,r=await post('from-desmos',{text:t}).catch(()=>({text:t}));if(code.value!==v)return;
const in_=v.slice(v.lastIndexOf('\n',s-1)+1,s).match(/^ *$/)?.[0]||'';write(s,z,r.text.trimEnd().split('\n').join('\n'+in_));said(r.left?`Pasted from Desmos; ${r.left} ${r.left===1?'line':'lines'} kept as latex`:'Pasted from Desmos as Hotplot')});

// ---- each block tinted by what it is
// a title alone on its line, with more than options under it, is a folder
const isFolder=(L,i)=>{const t=L[i].trim();if(!/^(?:"(?:[^"\\]|\\.)*"|(?:[^\s\d\W]|[^\x00-\x7f])\w*(?: +\w+)*)$/.test(t)||/^(ticker|every tick|if|then|else|with|for|action|when|match|table|record|enum|image|sequence|part)\b|^quote$/.test(t))return false;const to=lastUnder(L,i),d=deep(L[i]);let e=0;for(let j=i+1;j<=to;j++){const n=deep(L[j]);if(n<0||/^ *#(?!#)/.test(L[j]))continue;e||=n;if(n===e&&!/^ *\w+ *:/.test(L[j]))return e>d}return false};
const layer=document.createElement('div');layer.id='blocks';layer.setAttribute('aria-hidden','true');$('pad').prepend(layer);
let tinted=localStorage.hotplotBlocks!=='no';
// [{from, to (lines from 0, last one included), depth, kind}] of a program
// the rows a text goes on in: as an option, so every row reads right by itself
const flatTexts=t=>t.replace(/#.*$|"(?:[^"\\]|\\.)*"/gm,m=>m[0]==='#'||!m.includes('\n')?m:m.split('\n').map((r,i)=>i?' '.repeat(99)+'x: 0':m.slice(0,m.indexOf('\n')).trimEnd()+'"').join('\n'));
function blocksOf(text){text=flatTexts(text);const L=text.split('\n'),plain=L.map(l=>l.replace(/"(?:[^"\\]|\\.)*"/g,'""').replace(/#.*$/,'')),depth=l=>l.search(/\S/),out=[],body=new Map(),heads=[...text.matchAll(HEADS)].filter(m=>m[2]==='part').map(m=>m[3]).join('|');
for(let i=0;i<L.length;i++){const l=L[i],d=depth(l);if(d<0)continue;const t=l.slice(d);if(/^#(?!#)/.test(t))continue;let to=i;
if(/^folder\b/.test(t)||/^part +\w+ *\(.*\)\s*(?:#.*)?$/.test(t)||isFolder(L,i)){while(to+1<L.length&&/^\s+(open|hidden|showInFront|hideFromStudents) *:/.test(L[to+1])&&depth(L[to+1])>d)to++;out.push({from:i,to,depth:d,kind:'folder'});i=to;continue}
for(let j=i+1;j<L.length;j++){const e=depth(L[j]);if(e>=0&&e<=d)break;if(e>d)to=j}
const all=plain.slice(i,to+1).join('\n').slice(d),m=all.match(/^(?:draw +)?(?:var +|fcn +|action +|(?:num|number|numbers|list|point|points|color|colors|shape|shapes|part) +)?([^\s\d\W]\w*|[^\x00-\x7f\s]\w*) *(\([^()]*\))? *=(?!=)([^]*)$/),shown=/\n *show *: *yes\b/.test(all)||/^draw\b/.test(all);let kind='value';
if(/^##/.test(t)||/^(?:quote +)?"(?:[^"\\]|\\.)*"\s*$|^quote\s*$/.test(t))kind='note';else if(/^part +\w+ *=/.test(all)||new RegExp(`^(?:${heads||'-'}) *\\(`).test(all))kind='shown';else if(/^(sequence|action|every|ticker(?=\s))\b/.test(all)||/->/.test(all.replace(/\n *\w+ *:[^]*$/,'')))kind='action';else if(/^(image\b|"")/.test(all))kind='shown';else if(/^(include|raw)\b/.test(all))kind='folder';else if(/^(table|record|enum)\b/.test(all))kind='value';
else if(!m||/^[xyr]$/.test(m[1])&&!m[2])kind='shown';else if(m[2])kind='function';else if(shown)kind='shown';else if(/^\s*(?:[^]*\b)?(?:rgb|hsv|okhsv|oklab|oklch|lab)\s*\(/.test(m[3]))kind='color';
const b={from:i,to,depth:d,kind};out.push(b);if(m)body.set(m[1],{b,text:m[3]});else{const a=all.match(/^action +(\w+)/);if(a)body.set(a[1],{b,text:''})}i=to}
// UAll = Uwall, Cycle: made of actions, so an action; one that is only colours is a colour
for(let more=true;more;){more=false;for(const {b,text} of body.values())if(b.kind==='value'){const used=text.replace(/\bif\b[^]*?\bthen\b/g,' ').replace(/\n *\w+ *:[^]*$/,'').match(/[^\s\d\W]\w*|[^\x00-\x7f\s]\w*|\d/g)?.filter(w=>w!=='else')||[];
for(const k of['action','color'])if(used.length&&used.every(w=>body.get(w)?.b.kind===k)){b.kind=k;more=true}}}
return out}
let drawn='';const tint=()=>{const at=tinted&&shownLines();const s=tinted?blocksOf(full()).filter(b=>at.own[b.from]).map(b=>({...b,from:at.row[b.from],to:at.row[b.to]})).map(b=>`<div class="${b.kind}" style="top:calc(10px + ${b.from}*var(--row));height:calc(${b.to-b.from+1}*var(--row));left:calc(${b.depth}ch)"></div>`).join(''):'';if(s!==drawn)layer.innerHTML=drawn=s};
$('tints').onclick=()=>{tinted=!tinted;localStorage.hotplotBlocks=tinted?'yes':'no';$('tints').setAttribute('aria-pressed',tinted);tint()};$('tints').setAttribute('aria-pressed',tinted);

// ---- the card: what a word is, its value, where it comes from
const card=document.createElement('div');card.id='card';card.hidden=true;card.setAttribute('role','dialog');card.setAttribute('aria-label','What this is');document.body.append(card);
let asked=0,leaving=0,about_=null;const hideCard=()=>{clearTimeout(asked);clearTimeout(leaving);card.hidden=true;about_=null;extra.forEach(h=>h.unobserveAll?.());extra=[]};let extra=[];
const NAMES={number:'number',point:'point',shape:'shape',color:'colour',action:'action',equation:'equation'};
// {name, what, kind (for its colour), line (from 1), from, to (lines from 0)} of the word at a place of the text you see
function lookUp(at){const w=wordAt(at),name=w.text;if(!name||/^\d/.test(name))return null;const v=code.value,ls=v.lastIndexOf('\n',w.a-1)+1,before=v.slice(ls,w.a),bare=before.replace(/"(?:[^"\\]|\\.)*"/g,'');if(/#/.test(bare)||/"/.test(bare)&&!/\$\{[^}]*$/.test(before))return null;
const text=full(),L=text.split('\n'),here=lines(v.slice(0,w.a))-1,B=blocksOf(text),b=B.find(b=>b.from<=here&&here<=b.to),next=v.slice(w.b),known=words.cards[name];
if(name==='repeat'&&/^\s*repeat *:/.test(L[here]))return{name,known:{kind:'word',template:'repeat: yes\nrepeat: money > 3',text:'Under a sequence: when it is through, it starts again; always, or as long as the condition holds.'},kind:'folder'};
if(/^ *$/.test(before)&&/^ *:(?!:)/.test(next)&&known)return{name,known,kind:'folder'};
if(b&&b.kind!=='folder'){const head=L[b.from],params=(head.match(/^[^"=]*?\(([^()]*)\)\s*(?:=|$)/)?.[1]||'').split(',').map(x=>x.trim()),of=head.trim().match(/^(?:action +|fcn +|var +|(?:num|number|numbers|list|point|points|color|colors|shape|shapes|part) +)?([^\s(=]+)/)?.[1]||'';
if(before[before.length-1]!=='.'){for(let i=b.from+1;i<=b.to;i++)if(new RegExp(`^ +${name} *=(?!=)`).test(L[i])){let up=i;while(up>b.from&&(deep(L[up])<0||deep(L[up])>=deep(L[i])))up--;const loop=/^ *(for|with)\s*$/.test(L[up])||/^ *(for|with)\b/.test(L[up])&&up>b.from;return{name,what:loop?'loop variable':'local variable',more:`only inside ${of}`,kind:'',line:i+1,from:i,to:lastUnder(L,i)}}
if(params.includes(name)&&(here>b.from||w.a-ls>head.indexOf('(')))return{name,what:'parameter',more:`what ${of}(${params.join(', ')}) is given`,kind:'function',line:b.from+1,from:b.from,to:b.from};
for(let i=b.from;i<=b.to;i++)if(new RegExp(`\\b(?:for|with|lower *:|,)\\s+(?:[^"]*, *)?${name} *(?:=(?!=)|in\\b)|\\b(?:sum|product|integral)\\( *${name} *=`).test(L[i]))return{name,what:'loop variable',more:`only inside ${of}`,kind:'',line:i+1,from:i,to:i}}}
const point=before.match(/([^\s\d\W]\w*)\.$/)?.[1],by=point&&partCards[point],inPart=i=>{const to=lastUnder(L,i);for(let j=i+1;j<=to;j++)if(new RegExp(`^ +(?:\\w+ +)?${name} *(?:\\([^()]*\\))? *=(?!=)|^ +(?:sequence|enum|table|record|action) +${name}\\b`).test(L[j]))return j;return-1};
if(by?.about?.[name])return{name:`${point}.${name}`,known:{kind:'word',template:`${point}.${name}`,text:by.about[name]},kind:'action'};
if(by?.of&&partCards[by.of]){const j=inPart(partCards[by.of].line-1);if(j>=0)return{name,what:`in the part ${by.of}`,more:`of ${point}`,kind:'folder',line:j+1,from:j,to:lastUnder(L,j)}}
for(let i=here;i>=0&&!point;i--){const m=L[i].match(/^( *)part +(\w+) *\((.*)\)\s*(?:#.*)?$/);if(m&&deep(L[i])<=deep(L[here])&&lastUnder(L,i)>=here){if(new RegExp(`(?:^|, *)${name} *(?:,|=|$)`).test(m[3].trim()))return{name,what:'parameter',more:`what the part ${m[2]} is given`,kind:'function',line:i+1,from:i,to:i};break}}
const pc=!point&&partCards[name];if(pc&&new RegExp(`\\b${name}\\b`).test(L[pc.line-1]||''))return{name,what:pc.kind==='part'?`part, used ${pc.used===1?'once':pc.used+' times'}`:pc.kind==='use'?`the part ${pc.of}`:'sequence',more:pc.holds.length&&pc.kind!=='part'?`has ${pc.holds.map(h=>name+'.'+h).join(', ')}`:'',kind:pc.kind==='sequence'?'action':pc.kind==='use'?'shown':'folder',line:pc.line,from:pc.line-1,to:lastUnder(L,pc.line-1)};
const at_=own().get(name);if(at_&&before[before.length-1]!=='.'){const line=lines(text.slice(0,at_.at)),d=B.find(b=>b.from<=line-1&&line-1<=b.to),t=types[name];if(d&&line-1===d.from){const n=t?NAMES[t[0]]||t[0]:typeWords[line]?{fcn:'function',var:'value'}[typeWords[line]]||typeWords[line]:d.kind==='value'?'value':d.kind,plural=x=>x==='colour'?'colours':x+'s';
const what=t&&t[2]&&t[0]!=='action'?`function that gives a ${t[1]?'list of '+plural(n):n}`:t&&t[1]?'list of '+plural(n):t&&t[2]?'action with '+t[2].join(', '):n;const home=B.findLast(b=>b.kind==='folder'&&b.from<line-1&&b.depth<d.depth);
return{name,what,kind:d.kind,type:t,line,from:d.from,to:d.to,home:home&&L[home.from].trim().replace(/^folder +/,'').replace(/^"|"$/g,'')}}}
return known?{name,known,kind:known.kind==='word'?'folder':'function'}:null}
const flash=(a,b)=>{const at=shownLines(),i=at.row[a],n=at.row[b]-i+1,f=document.createElement('div');f.className='flash';f.style.cssText=`top:calc(10px + ${i}*var(--row));height:calc(${n}*var(--row))`;$('pad').querySelectorAll('.flash').forEach(x=>x.remove());$('pad').append(f);f.onanimationend=()=>f.remove()};
const showMe=k=>{hideCard();const L=full().split('\n'),start=L.slice(0,k.line-1).join('\n').length+(k.line>1?1:0),at=L[k.line-1].search(new RegExp(`(?<![\\w\u0370-\u03ff])${k.name}(?![\\w\u0370-\u03ff])`));reveal(start+Math.max(0,at));go(k.line);const p=reveal(start+Math.max(0,at));code.setSelectionRange(p,p+(at<0?0:k.name.length));flash(k.from,k.to)};
const itemOf=k=>{const p=places[k.line];return p&&graph&&!bad.size&&places.of===lines(full())?{n:p[0],e:graph.expressions.list[p[0]-1]}:null};
function drawCurve(box_,e,name_){const head=e.latex?.match(/^(.+?)\\left\(/)?.[1];if(!head)return;const n=121,h=calc.HelperExpression({latex:`${head}\\left(\\left[0...${n-1}\\right]\\cdot 10/${n-1}-5\\right)`.replace(`10/${n-1}`,`\\frac{10}{${n-1}}`)});extra.push(h);h.observe('listValue',()=>{const y=h.listValue;if(!Array.isArray(y)||about_===null||y.length!==n)return;const ok=y.filter(Number.isFinite);if(ok.length<n*.4||box_.querySelector('canvas'))return;const s=[...ok].sort((a,b)=>a-b);let lo=s[Math.floor(ok.length*.03)],hi=s[Math.ceil(ok.length*.97)-1];if(hi-lo<1e-9){lo-=1;hi+=1}const pad=(hi-lo)*.12;lo-=pad;hi+=pad;
const c=document.createElement('canvas'),W=260,H=96,z=devicePixelRatio||1;c.width=W*z;c.height=H*z;c.style.cssText=`width:${W}px;height:${H}px`;const g=c.getContext('2d');g.scale(z,z);const X=i=>i/(n-1)*W,Y=v=>H-(v-lo)/(hi-lo)*H;g.strokeStyle='#52676a';g.beginPath();g.moveTo(W/2,0);g.lineTo(W/2,H);if(lo<0&&hi>0){g.moveTo(0,Y(0));g.lineTo(W,Y(0))}g.stroke();g.strokeStyle='#f0d070';g.lineWidth=2;g.beginPath();let on=false;y.forEach((v,i)=>{if(!Number.isFinite(v)){on=false;return}on?g.lineTo(X(i),Y(v)):g.moveTo(X(i),Y(v));on=true});g.stroke();
box_.append(c,Object.assign(document.createElement('div'),{className:'dim',textContent:`from -5 to 5; height ${short(+lo.toPrecision(3))} to ${short(+hi.toPrecision(3))}`}));position()})}
let spot=[0,0,0];const position=()=>{const[x,top,bottom]=spot,r=card.getBoundingClientRect();card.style.left=Math.max(6,Math.min(x,innerWidth-r.width-8))+'px';card.style.top=(bottom+r.height+8<innerHeight||top<r.height+8?Math.min(bottom+4,Math.max(6,innerHeight-r.height-8)):top-r.height-4)+'px'};
function tellAbout(at){const k=lookUp(at);if(!k)return hideCard();const id=k.name+(k.line||'');if(about_===id&&!card.hidden)return;hideCard();about_=id;shut();const make=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!==undefined)e.textContent=x;return e},add=(...a)=>{const e=make(...a);card.append(e);return e};card.replaceChildren();
const h=add('h2');h.append(make('span','',k.name),make('span','kind '+(k.kind||''),k.known?{function:'Desmos function',hidden:'hidden Desmos function',word:'word of Hotplot'}[k.known.kind]:k.what));
const code_=(t,own_)=>{const p=add('pre');p.innerHTML=colours(t.split('\n'),own_||new Set()).join('\n')};
if(k.known){add('p','',k.known.text);if(k.known.geometry)add('p','dim','Belongs to Desmos’s geometry tool: the graphing calculator refuses it.');add('p','dim','Template');code_(k.known.template.split(' or ').join('\n'));if(k.known.example){add('p','dim','Example');code_(k.known.example+(k.known.value?`   # ${k.known.value}`:''))}}
else{const it=itemOf(k),where=[`Line ${k.line}`,k.home&&`in “${k.home}”`,it&&k.type&&`number ${it.n} in Desmos`,k.more].filter(Boolean).join(' · ');add('p','dim',where);
if(it&&k.type&&it.e?.latex&&!k.type[2]&&k.type[0]!=='action'){const a=calc.expressionAnalysis[it.e.id],v=a?.evaluation?.value,t=v!==undefined&&v!==null?saying(v):k.type[0]==='point'?point(it.e).replace(/^$/,''):'';if(t)add('p','','Now: '+t)}
const L=full().split('\n').slice(k.from,k.to+1),cut=Math.min(...L.filter(l=>l.trim()).map(deep)),few=L.length>12?[...L.slice(0,11),' '.repeat(cut)+`# … ${L.length-11} more lines`]:L;code_(few.map(l=>{l=l.slice(cut);return l.length>90?l.slice(0,88)+' …':l}).join('\n'),new Set(own().keys()));
if(it&&k.type?.[2]?.length===1&&k.type[0]==='number'&&!k.type[1])drawCurve(add('div'),it.e,k.name);
const b=add('button','go','→ Show me');b.onclick=()=>showMe(k)}
card.hidden=false;const s=wordAt(at),v=code.value,r=code.getBoundingClientRect(),row_=v.slice(0,s.a).split('\n').length-1,col=s.a-v.lastIndexOf('\n',s.a-1)-1;spot=[r.left+6+col*unit(),r.top+10+row_*row(),r.top+10+(row_+1)*row()];position()}
const under=e=>{const r=code.getBoundingClientRect(),i=Math.floor((e.clientY-r.top-10)/row()),k=Math.floor((e.clientX-r.left-6)/unit()),L=code.value.split('\n');return i<0||i>=L.length||k<0||k>=L[i].length||!/[\w\u0370-\u03ff]/.test(L[i][k])?-1:lineStart(L,i)+k};
code.addEventListener('pointermove',e=>{if(e.buttons||e.pointerType==='touch')return;const at=under(e);clearTimeout(asked);if(at<0){if(!card.hidden){clearTimeout(leaving);leaving=setTimeout(hideCard,250)}return}asked=setTimeout(()=>{clearTimeout(leaving);tellAbout(at)},card.hidden?420:160)});
code.addEventListener('pointerleave',()=>{clearTimeout(asked);if(!card.hidden)leaving=setTimeout(hideCard,300)});card.addEventListener('pointerenter',()=>{clearTimeout(leaving);clearTimeout(asked)});card.addEventListener('pointerleave',()=>{leaving=setTimeout(hideCard,250)});
code.addEventListener('dblclick',()=>{clearTimeout(asked);tellAbout(code.selectionStart)});code.addEventListener('pointerdown',()=>{clearTimeout(asked);if(!card.hidden)hideCard()});code.addEventListener('input',hideCard);$('edit').addEventListener('scroll',()=>{if(!card.hidden)hideCard()});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!card.hidden){e.stopPropagation();hideCard()}else if(e.ctrlKey&&e.key==='i'&&document.activeElement===code){e.preventDefault();tellAbout(code.selectionStart)}},true);
