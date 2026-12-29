-- Scribe 3 firmware 5.20.1.0.2, Kindle StrokeRendering ARM hard-float ABI.
local ffi=require("ffi")
local lib=ffi.load("libKindleHWRCanvasShared.so")
local cpp=ffi.load("libstdc++.so.6")
local str="_ZNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEE"
local mgr="_ZN6Kindle15StrokeRendering6DryInk13DryInkManager"
local function method(owner,prefix,suffix,params)
    local symbol=prefix..suffix
    ffi.cdef("void "..symbol.."(void *"..params..");")
    return owner[symbol]
end
local name=ffi.new("uint64_t[4]")
local self=ffi.new("uint64_t[8]")
local function api(suffix,params)
    return method(lib,mgr,suffix,params or "")
end
local init=api("C1EbRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEb",",bool,const void *,bool")
local setWindow=api("18setActiveXWindowIDEmb",",unsigned long,bool")
local mode=api("13setStylusModeENS0_10StylusModeE",",int")
local penWidth=api("18setStylusThicknessEf",",float")
local rubberWidth=api("18setRubberThicknessEf",",float")
local clear=api("24clearFrontBufferStateAllEv")
local terminate=api("9terminateEv")
local destroy=api("D1Ev")
local nameInit=method(cpp,str,"C1EPKcRKS3_",",const char*,void*")
local nameFree=method(cpp,str,"D1Ev","")
local ink={}
function ink.start(win)
    nameInit(name,"KindleTablet",ffi.new("char[1]"))
    init(self,true,name,true)
    setWindow(self,win,false)
    penWidth(self,5)
    rubberWidth(self,64)
    mode(self,0)
end
function ink.visible(enabled)
    mode(self,enabled and 0 or 11)
end
function ink.clear()
    clear(self)
end
function ink.stop()
    mode(self,11)
    terminate(self)
    destroy(self)
    nameFree(name)
end
return ink
