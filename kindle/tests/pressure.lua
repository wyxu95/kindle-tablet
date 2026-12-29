-- Run from the repository root with LuaJIT. Exercise pad.lua against an in-memory X11 line recorder.
local src=assert(io.open("kindle/pad.lua")):read("*a")
local drawing=assert(src:match("(local points=ffi.new.-)\nrect%(0,h,1%)"))
local test=[=[
local ffi=require("ffi")
ffi.cdef[[typedef struct {short x,y;} Point;]]
local w,h,bar,turn,win=1986,2648,140,0,1
local scale,dx,dy=1,0,0
local origin={[0]=0,[1]=0}
local function view(a,b) return a,b end
local function now() return 1 end
local function noop() end
local header,flush=noop,noop
local sizes,size={}
local x={XCreatePixmap=noop,XDefaultDepth=noop,XSetForeground=noop,XCopyArea=noop,
    XFillRectangle=noop,XSetLineAttributes=function(_,_,width) size=width end,
    XDrawLines=function(_,_,_,_,n)
        for i=1,n-1 do sizes[#sizes+1]=size end
    end}
]=] .. drawing .. [[

local sequence=0
local function sample(p,flags)
    sequence=sequence+1
    frame({[0]=4000+sequence,8000,p,0,0,flags,0,sequence})
end
for _,p in ipairs({380,380,3420,3420,380}) do sample(p,3) end
sample(0,0)
local function check(k)
    local expected={4,4,12,12,4}
    assert(#sizes==#expected)
    for i,v in ipairs(expected) do
        assert(sizes[i]==v*k,("segment %d: expected %d, got %d"):format(i,v*k,sizes[i]))
    end
end
check(1)
for _,k in ipairs({2,0.5,1}) do
    scale,dx,dy=k,50,-20
    sizes={}
    repaint()
    check(k)
end
sizes={}
sample(100,5)
sample(3800,5)
sample(0,0)
assert(sizes[1]==64 and sizes[2]==64)
local enabled=true
ink={clear=noop,visible=function(on) enabled=on end}
local saved=#history
sizes={}
frame({[0]=1,[6]=9})
assert(not enabled and controlling)
sample(2000,3)
sample(1800,5)
sample(0,0)
rotate(1)
assert(#sizes==0 and #history==saved and count==0)
frame({[0]=0,[6]=9})
assert(enabled and not controlling and #sizes==7)
sample(380,3)
sample(0,0)
assert(#history==saved+1)
print("pressure and control-mode replay passed")
]]
assert(loadstring(test))()
