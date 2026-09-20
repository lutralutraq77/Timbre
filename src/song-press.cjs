// Touch/pen holds open actions without swallowing ordinary taps or scrolling.
function createSongPress(open, {setTimer=setTimeout, clearTimer=clearTimeout, now=Date.now}={}) {
  let pending=null, timer=null, suppressUntil=0;
  const cancel=()=>{clearTimer(timer);timer=null;pending=null;};
  return {
    start(event,track){
      cancel();suppressUntil=0;
      if(!track||!['touch','pen'].includes(event.pointerType)||event.isPrimary===false||event.button>0)return;
      const {pointerId,clientX,clientY,currentTarget}=event;
      pending={pointerId,clientX,clientY};
      timer=setTimer(()=>{if(!pending||currentTarget?.isConnected===false)return;pending=null;timer=null;suppressUntil=now()+1500;open({clientX,clientY,preventDefault(){},stopPropagation(){}},track);},500);
    },
    move(event){if(pending&&event.pointerId===pending.pointerId&&Math.hypot(event.clientX-pending.clientX,event.clientY-pending.clientY)>10)cancel();},
    end(){if(suppressUntil)suppressUntil=now()+1500;cancel();},
    cancel,
    freshPointer(){cancel();suppressUntil=0;},
    context(){if(pending){cancel();suppressUntil=now()+1500;}},
    click(event){if(event.detail!==0&&now()<suppressUntil){event.preventDefault();event.stopImmediatePropagation();suppressUntil=0;}},
  };
}
module.exports={createSongPress};
