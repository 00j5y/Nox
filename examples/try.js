// Offline interaction study. The SVGs come from Rust with example data only.
const examples = [...document.querySelectorAll('main button')];
const stage = document.querySelector('#stage');
const pages = [1,3,4,2,9,5];
const names = ['Accueil','Focus','Chrono','Musique','Système','Agenda'];
const nav = document.querySelector('nav');
const note = document.querySelector('#note');
const NS = 'http://www.w3.org/2000/svg';
const tracks = ['Violet Hours','Lunar Tide','Afterglow'];
const focus = {seconds:508, length:1500};
const watch = {seconds:168};
const music = {seconds:86, length:228, track:0};
const icons = {play:'<!--play-->', pause:'<!--pause-->'};
let index, tick, labels, fill, main;
const now = () => performance.now()/1000;
const elapsed = clock => clock.seconds + (clock.start == null ? 0 : now()-clock.start);
function toggle(clock) {
    if (clock.start == null) clock.start=now();
    else { clock.seconds=elapsed(clock); clock.start=null }
}
function reset(clock,seconds=0) { clock.seconds=seconds; clock.start=null }
function duration(s) {
    return [Math.floor(s/60),Math.floor(s%60)].map(n=>String(n).padStart(2,'0')).join(':');
}
function short(s) { return Math.floor(s/60)+':'+String(Math.floor(s%60)).padStart(2,'0') }
function render() {
    clearTimeout(tick);
    if(document.hidden)return;
    const clock=[null,focus,watch,music][index];
    if(!clock)return;
    const value=elapsed(clock);
    const running=clock.start!=null;
    let ratio;
    if(index===1){
        const left=Math.max(0,clock.length-value);
        labels[1].textContent=left ? duration(Math.ceil(left)) : 'Time’s up';
        labels[2].textContent=left ? clock.length/60+' minute session' : 'Session complete';
        ratio=left ? value/clock.length : 1;
        if(!left)reset(clock);
    }else if(index===2){
        labels[1].textContent=duration(value);
        ratio=value%60/60;
    }else{
        if(value>=clock.length){reset(clock);clock.track=(clock.track+1)%3;if(running)toggle(clock);return render()}
        labels[1].textContent=tracks[clock.track];
        labels[3].textContent=short(value);
        labels[4].textContent='-'+short(clock.length-Math.floor(value));
        stage.querySelectorAll('.pulse').forEach(el=>el.style.animationPlayState=running?'running':'paused');
        ratio=value/clock.length;
    }
    const on=clock.start!=null, word=on?'Pause':index===3?'Play':'Start';
    main.icon.setAttribute('d',on?icons.pause:icons.play);
    if(main.label)main.label.textContent=word;
    stage.querySelector('[data-control="1"]').setAttribute('aria-label',word);
    if(index===3)fill.setAttribute('width',String(+fill.previousElementSibling.getAttribute('width')*ratio));
    else fill.setAttribute('stroke-dasharray',100*ratio+' 200');
    if(clock.start!=null)tick=setTimeout(render,Math.max(20,Math.ceil(1000*(1-value%1))));
}
function press(n) {
    if(index===0){
        if(n===1){reset(focus);focus.length=1500;toggle(focus)}
        return jump([2,1,3][n]);
    }
    if(index===4)return jump([0,2,1][n]);
    if(index===5){
        if(n===1){note.textContent='Exemple · Design review dans 12 min. Aucun calendrier consulté.';return}
        return jump(n===0?0:1);
    }
    const clock=[null,focus,watch,music][index];
    if(n===1)toggle(clock);
    else if(index===3){
        const playing=clock.start!=null;
        reset(clock); clock.track=(clock.track+(n===0?2:1))%3;
        if(playing)toggle(clock);
    }else if(n===0)reset(clock);
    else if(index===1)focus.length=Math.min(10800,focus.length+60);
    else return jump(1);
    render();
}
function jump(n){
    index=(n+6)%6;
    const source=examples[pages[index]];
    const svg=source.querySelector('svg').cloneNode(true);
    svg.setAttribute('viewBox','-14 0 396 208');
    stage.replaceChildren(svg);
    stage.className='wall w'+pages[index]%4+' play';
    note.textContent='Balaye l’encoche ou touche ses commandes. Données fictives.';
    for(const [i,b] of [...nav.children].entries())b.setAttribute('aria-pressed',String(i===index));
    const body=svg.querySelector('.body');
    labels=body.querySelectorAll('text');
    const glyphs=[...body.querySelectorAll('.icon')].slice(0,6);
    const keys=[...body.querySelectorAll('rect[height="32"]')].slice(-3);
    fill=index===3?body.querySelector('.level'):body.querySelectorAll('.ring')[1];
    const after=[];
    const knobs=[...body.querySelectorAll('.icon')].slice(-5);
    for(let el=keys[1]?.nextElementSibling;el&&el!==keys[2];el=el.nextElementSibling)after.push(el);
    main=index===3 ? {icon:knobs[2]} : {icon:after.find(el=>el.matches('.icon')),label:after.find(el=>el.matches('text'))};
    function zone(x,y,w,h,title,action){
        const el=document.createElementNS(NS,'rect');
        for(const [k,v] of Object.entries({x,y,width:w,height:h,fill:'transparent',tabindex:0,role:'button','aria-label':title}))el.setAttribute(k,v);
        el.onclick=action;
        el.onkeydown=e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();action()}};
        body.append(el);
        return el;
    }
    if(index!==3)zone(16,69,336,62,'Carte suivante',()=>jump(index+1));
    else zone(16,69,336,52,'Lecteur plein écran',()=>document.querySelector('#lecteur').scrollIntoView({behavior:'smooth'}));
    glyphs.forEach((el,i)=>{const m=el.transform.baseVal.consolidate().matrix;zone(m.e+12*m.a-12.5,41,25,26,names[i],()=>jump(i))});
    const actions=[null,['Remettre à zéro','Pause','Plus une minute'],['Remettre à zéro','Pause','Focus']][index]||['Aujourd’hui','Action','Focus'];
    keys.forEach((el,i)=>zone(el.x.baseVal.value,el.y.baseVal.value-3,el.width.baseVal.value,38,actions[i],()=>press(i)).dataset.control=i);
    if(index===3)knobs.slice(1,4).forEach((el,i)=>{const m=el.transform.baseVal.consolidate().matrix;zone(m.e+12*m.a-18,145,36,36,['Précédent','Pause','Suivant'][i],()=>press(i)).dataset.control=i});
    if(index===3)zone(58,122,252,22,'Avancer dans le morceau',e=>{
        const progress=e?.clientX ? (new DOMPoint(e.clientX,e.clientY).matrixTransform(svg.getScreenCTM().inverse()).x-66)/236 : .5;
        music.seconds=Math.min(227,Math.max(0,Math.round(progress*228)));
        if(music.start!=null)music.start=now();
        render();
    });
    render();
}
for(const [i,name] of names.entries()){
    const b=document.createElement('button');b.textContent=name;b.onclick=()=>jump(i);nav.append(b);
}
let startX;
stage.onpointerdown=e=>{startX=e.clientX};
stage.onpointercancel=()=>{startX=null};
stage.onpointerup=e=>{
    if(startX!=null&&Math.abs(startX-e.clientX)>38)jump(index+(startX>e.clientX?1:-1));
    startX=null;
};
document.addEventListener('visibilitychange',render);
jump(3);
