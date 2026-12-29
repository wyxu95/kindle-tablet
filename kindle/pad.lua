local ffi = require("ffi")
ffi.cdef[[
typedef unsigned long Window;
void *XOpenDisplay(const char *);
Window XDefaultRootWindow(void *);
int XDefaultScreen(void *);
void *XDefaultVisual(void *, int);
int XDisplayWidth(void *, int);
int XDisplayHeight(void *, int);
Window XCreateSimpleWindow(void *, Window, int, int, unsigned, unsigned, unsigned, unsigned long, unsigned long);
int XStoreName(void *, Window, const char *);
int XSelectInput(void *, Window, long);
int XMapRaised(void *, Window);
int XFlush(void *);
int XSync(void *,int);
int XPending(void *);
int XNextEvent(void *, void *);
int XCloseDisplay(void *);
void *cairo_xlib_surface_create(void *, Window, void *, int, int);
void *cairo_create(void *);
void cairo_save(void *);
void cairo_restore(void *);
void cairo_translate(void *, double, double);
void cairo_rotate(void *, double);
void cairo_set_source_rgb(void *, double, double, double);
void cairo_set_font_size(void *, double);
void cairo_show_text(void *, const char *);
void cairo_text_extents(void *,const char *,double *);
void cairo_move_to(void *, double, double);
void cairo_rectangle(void *, double, double, double, double);
void cairo_fill(void *);
void cairo_surface_flush(void *);
void cairo_surface_destroy(void *);
void cairo_destroy(void *);
typedef struct { short x,y; } Point;
void *XCreateGC(void *, Window, unsigned long, void *);
int XDefaultDepth(void *,int);
Window XCreatePixmap(void *,Window,unsigned,unsigned,unsigned);
int XFreePixmap(void *,Window);
int XCopyArea(void *,Window,Window,void *,int,int,unsigned,unsigned,int,int);
int XSetForeground(void *,void *,unsigned long);
int XSetLineAttributes(void *,void *,unsigned,int,int,int);
int XFillRectangle(void *, Window, void *, int, int, unsigned, unsigned);
int XDrawLines(void *, Window, void *, Point *, int, int);
int XTranslateCoordinates(void *,Window,Window,int,int,int *,int *,Window *);
struct pollfd { int fd; short events,revents; };
int clock_gettime(int, long *);
int poll(struct pollfd *, unsigned long, int);
int open(const char *, int);
int close(int);
int read(int, void *, unsigned);
int write(int, const void *, unsigned);

]]
local x, c, sys = ffi.load("libX11.so.6"), ffi.load("libcairo.so.2"), ffi.C
local d = x.XOpenDisplay(":0")
assert(d ~= nil)
local screen = x.XDefaultScreen(d)
local w,h = x.XDisplayWidth(d,screen),x.XDisplayHeight(d,screen)
local win = x.XCreateSimpleWindow(d,x.XDefaultRootWindow(d),0,0,w,h,0,0,0xffffff)
x.XStoreName(d,win,"L:A_N:application_A:KindleTablet_PC:N_ID:org.kindletablet.pad_WT:true_O:U")
x.XSelectInput(d,win,4+8+256+32768+65536+131072)
x.XMapRaised(d,win)
local surface = c.cairo_xlib_surface_create(d,win,x.XDefaultVisual(d,screen),w,h)
local ctx = c.cairo_create(surface)
local function gray(v) c.cairo_set_source_rgb(ctx,v,v,v) end
local function rect(y,height,v)
    gray(v)
    c.cairo_rectangle(ctx,0,y,w,height)
    c.cairo_fill(ctx)
end
local ext=ffi.new("double[6]")
local function center(mid,y,size,text)
    c.cairo_set_font_size(ctx,size)
    c.cairo_text_extents(ctx,text,ext)
    c.cairo_move_to(ctx,mid-ext[0]-ext[2]/2,y)
    c.cairo_show_text(ctx,text)
end
local keys={"Undo","Redo","Brush","Erase","[","]","-","+","Reset","Screen","Clear","Exit"}
local actions={Undo="U",Redo="R",Brush="B",Erase="E",Reset="F",Screen="D",Clear="C",Exit="X"}
local dial
local hostWidth=360
local bar = 140
local turn,span=0,w
local function view(a,b)
    if turn==1 then return h-1-b,a end
    if turn==2 then return w-1-a,h-1-b end
    if turn==3 then return b,w-1-a end
    return a,b
end
local scale,dx,dy=1,0,0
local clock=ffi.new("long[2]")
local function now()
    sys.clock_gettime(1,clock)
    return tonumber(clock[0])+tonumber(clock[1])/1e9
end
local status = "Offline"
local hosts,choosing={},false
local function header()
    c.cairo_save(ctx)
    if turn==1 then c.cairo_translate(ctx,0,h)
    elseif turn==2 then c.cairo_translate(ctx,w,h)
    elseif turn==3 then c.cairo_translate(ctx,w,0) end
    c.cairo_rotate(ctx,-turn*math.pi/2)
    gray(0)
    c.cairo_rectangle(ctx,0,0,span,bar)
    c.cairo_fill(ctx)
    gray(1)
    center(hostWidth/2,53,32,choosing and "Back" or "Switch PC")
    center(hostWidth/2,106,29,status)
    local items=choosing and hosts or keys
    local step=(span-hostWidth)/math.max(1,#items)
    for i,text in ipairs(items) do
        local left=hostWidth+(i-1)*step
        gray(0.55)
        c.cairo_rectangle(ctx,left,26,2,bar-52)
        c.cairo_fill(ctx)
        gray(1)
        if text=="Reset" then text=math.floor(scale*100+0.5).."%" end
        local size=#text==1 and 54 or math.min(span<2200 and 29 or 36,step*1.35/#text)
        center(left+step/2,86,size,text)
    end
    c.cairo_restore(ctx)
end
local function flush()
    c.cairo_surface_flush(surface)
    x.XFlush(d)
end
local pen = sys.open("events",0)
assert(pen >= 0)
local clear = sys.open("clear",2049) -- O_WRONLY | O_NONBLOCK
assert(clear >= 0)
local polling = ffi.new("struct pollfd[1]")
polling[0].fd,polling[0].events = pen,1
local buf,xe = ffi.new("short[256][8]"),ffi.new("int[24]")
local origin,child=ffi.new("int[2]"),ffi.new("Window[1]")
local gc=x.XCreateGC(d,win,0,nil)
local points=ffi.new("Point[4096]")
local pressure=ffi.new("uint16_t[4096]")
local count,prev,eraser=0,nil,false
local ink
local controlling=false
local running=true
local history,redo={},{}
local page=x.XCreatePixmap(d,win,w,h,x.XDefaultDepth(d,screen))
local transformed=ffi.new("Point[4096]")
local dirty,lastPaint=false,0
-- Use the same sampled widths for the first draw and every transformed replay.
local function line(target,p,n,weights,k,rubber)
    x.XSetForeground(d,gc,rubber and 0xffffff or 0)
    local first=0
    while first<n-1 do
        local last=first+1
        local width=rubber and 64 or 3+math.floor(weights[last]/380)
        while last<n-1 and (rubber or 3+math.floor(weights[last+1]/380)==width) do
            last=last+1
        end
        x.XSetLineAttributes(d,gc,math.max(1,math.floor(width*k+0.5)),0,2,1)
        x.XDrawLines(d,target,gc,p+first,last-first+1,0)
        first=last
    end
end
local function repaint()
    if ink then ink.clear() end
    x.XSetForeground(d,gc,0xffffff)
    x.XFillRectangle(d,page,gc,0,0,w,h)
    for _,stroke in ipairs(controlling and {} or history) do
        local k=scale/stroke.scale
        for i=0,stroke.n-1 do
            local pt=stroke.points[i]
            transformed[i].x=math.max(-32000,math.min(32000,(pt.x-stroke.x)*k+dx))
            transformed[i].y=math.max(-32000,math.min(32000,(pt.y-stroke.y)*k+dy))
        end
        line(page,transformed,stroke.n,stroke.pressure,k,stroke.eraser)
    end
    local left,top=turn==1 and bar or 0,turn==0 and bar or 0
    local cw,ch=w-(turn%2==1 and bar or 0),h-(turn%2==0 and bar or 0)
    x.XCopyArea(d,page,win,gc,left,top,cw,ch,left,top)
    header()
    flush()
    dirty=false
    lastPaint=now()
end
local painted=0
local function draw()
    if count>1 then
        local copy=ffi.new("Point[?]",count)
        ffi.copy(copy,points,count*ffi.sizeof("Point"))
        local weights=ffi.new("uint16_t[?]",count)
        ffi.copy(weights,pressure,ffi.sizeof(weights))
        history[#history+1]={n=count,points=copy,pressure=weights,eraser=eraser,scale=scale,x=dx,y=dy}
        redo={}
        if painted<count then line(win,points,count,pressure,1,eraser) end
    end
    count,painted=0,0
end
local function commit()
    if count<=painted or count<2 then return end
    local first=math.max(0,painted-1)
    line(win,points+first,count-first,pressure+first,1,eraser)
    painted=count
end
local function rotate(nextTurn)
    draw()
    turn=nextTurn
    span=turn%2==0 and w or h
    repaint()
end
local function hit(u,v)
    if v<0 or v>=bar or u<0 or u>=span then return end
    if u<hostWidth then return "S" end
    local items=choosing and hosts or keys
    local i=math.floor((u-hostWidth)*#items/(span-hostWidth))+1
    if choosing then return hosts[i] and string.char(96+i) end
    return actions[keys[i]] or keys[i]
end
local function activate(action)
    if not action then return end
    if action=="S" then choosing=not choosing;header();return end
    if action=="X" then running=false;return end
    if choosing then choosing=false;header() end
    if controlling then
        sys.write(clear,action,1)
        return
    end
    if action=="C" then
        count,painted=0,0
        history,redo={},{}
        repaint()
    elseif action=="U" and #history>0 then
        redo[#redo+1]=table.remove(history)
        repaint()
    elseif action=="R" and #redo>0 then
        history[#history+1]=table.remove(redo)
        repaint()
    end
    sys.write(clear,action,1)
end
local menuPress,penNear
local lastFinger,lastFingerAt=nil,-1
local function frame(r)
    if r[6]==9 then
        local hide=r[0]==1
        if hide~=controlling then
            draw()
            controlling=hide
            if ink then ink.visible(not hide) end
            repaint()
        end
        return
    end
    if r[6]==2 then rotate(r[0]);return end
    if bit.band(r[6],255)==8 then
        draw()
        local v=ffi.cast("float *",r)
        scale,dx,dy=tonumber(v[0]),tonumber(v[1]),tonumber(v[2])
        dirty=true
        return
    end
    if prev and (r[7]-prev)%65536~=1 then
        io.stderr:write("display sequence gap ",prev," ",r[7],"\n")
        draw()
    end
    prev=r[7]
    local a,b = r[0]*w/16782-origin[0],r[1]*h/22376-origin[1]
    local rubber=bit.band(r[5],4)~=0
    local u,depth=view(a,b)
    penNear=bit.band(r[5],6)~=0
    if bit.band(r[5],32)~=0 then
        local action=hit(u,depth)
        if menuPress==nil then
            menuPress=action or false
            if action==lastFinger and now()-lastFingerAt<0.25 then menuPress=false end
        elseif action~=menuPress then menuPress=false end
        return
    elseif menuPress~=nil then
        local action=menuPress
        menuPress=nil
        if ink then ink.clear() end
        if action then activate(action) end
        header()
        return
    end
    if controlling then return end
    if bit.band(r[5],1)==0 or depth<bar+20 then draw();return end
    if eraser~=rubber then draw() end
    -- Retire the native overlay once per eraser stroke before painting white.
    if ink and rubber and count==0 then ink.clear() end
    eraser=rubber
    if dirty then repaint() end
    if count==4096 then
        draw()
        points[0]=points[4095]
        pressure[0]=pressure[4095]
        count=1
    end
    pressure[count]=r[2]
    points[count].x,points[count].y=a,b
    count=count+1
    if count==1 then points[1]=points[0];pressure[1]=pressure[0];count=2 end
end
rect(0,h,1)
flush()
x.XSync(d,0)
if os.getenv("KT_INK")=="1" then
    ink=dofile("/mnt/userstore/extensions/kindle-tablet/ink.lua")
    ink.start(win)
end
local checked=0
while running do
    while x.XPending(d)>0 do
        x.XNextEvent(d,xe)
        local kind=xe[0]
        if kind==12 or kind==22 then
            x.XTranslateCoordinates(d,win,x.XDefaultRootWindow(d),0,0,origin,origin+1,child)
            header()
        elseif kind==18 or (kind==15 and xe[5]==2) then running=false
        elseif kind==5 then dial=nil
        elseif kind==6 and dial then
            local u,v=view(xe[8],xe[9])
            local delta=u-dial.start
            if v<0 or v>=bar then dial=nil
            elseif math.abs(delta)>=80 then
                sys.write(clear,delta>0 and dial.plus or dial.minus,1)
                dial.start=u
            end
        elseif kind==4 and not penNear and menuPress==nil then
            dial=nil
            local u,v=view(xe[8],xe[9])
            local action=hit(u,v)
            lastFinger,lastFingerAt=action,now()
            if action=="[" or action=="]" then dial={start=u,minus="[",plus="]"}
            elseif action=="-" or action=="+" then dial={start=u,minus="-",plus="+"} end
            activate(action)
        end
    end
    if not running then break end
    if os.time()~=checked then
        checked=os.time()
        local f=io.open("status")
        if f then
            local value=f:read("*l")
            local items={}
            for name in f:lines() do items[#items+1]=name end
            f:close()
            if value and (value~=status or table.concat(items)~=table.concat(hosts)) then
                status,hosts=value,items
                header()
            end
        end
    end
    if dirty and now()-lastPaint>=0.075 then repaint() end
    flush()
    sys.poll(polling,1,25)
    if polling[0].revents~=0 then
        local n=sys.read(pen,buf,ffi.sizeof(buf))
        if n<=0 then break end
        for i=0,n/16-1 do frame(buf[i]) end
        -- WetInk draws the live tip. Commit the X11 stroke on lift.
        if not ink or eraser then commit() end
    end
end
x.XFreePixmap(d,page)
if ink then ink.stop() end
sys.close(clear)
sys.close(pen)
c.cairo_destroy(ctx)
c.cairo_surface_destroy(surface)
x.XCloseDisplay(d)
os.remove("events")
os.remove("clear")
os.remove("status")
