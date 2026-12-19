## Original mr_on_enter/mr_on_exit with controlled channel state; no actual playback.
init 1000 python:
    import json as _ms_json
    import os as _ms_os
    import hashlib as _ms_hash
    def _capture_music_sessions():
        validation=_ms_os.path.normcase(_ms_os.path.realpath(_ms_os.path.join(config.basedir,"..")))
        for p in [config.basedir,config.gamedir,config.savedir,_ms_os.path.join(config.gamedir,"saves")]+list(config.extra_savedirs):
            assert _ms_os.path.commonpath([validation,_ms_os.path.normcase(_ms_os.path.realpath(p))])==validation,p
        assert not config.save_persistent
        names=["get_playing","get_pause","is_playing","set_pause","play","queue","stop"]
        old={k:getattr(renpy.music,k) for k in names}
        old_main=store.main_menu
        old_snapshot=dict(store._mr_audio_snapshot)
        rows=[]
        try:
            for main in [False,True]:
                for saved in [None,"audio/01.ogg"]:
                    for preview in [None,"audio/01.ogg","audio/02.ogg"]:
                        for music_paused in [False,True]:
                            for ambient_paused in [False,True]:
                                state={"music":saved,"music_paused":music_paused,"ambient_paused":ambient_paused}
                                calls=[]
                                renpy.music.get_playing=lambda channel: state["music"] if channel=="music" else "audio/se_02.ogg"
                                renpy.music.get_pause=lambda channel: state[channel+"_paused"]
                                renpy.music.is_playing=lambda channel: bool(state["music"]) if channel=="music" else True
                                def pause(value,channel):
                                    state[channel+"_paused"]=bool(value)
                                    calls.append({"op":"pause","channel":channel,"value":bool(value)})
                                def play(path,**kwargs):
                                    state["music"]=path
                                    calls.append(dict(op="play",path=path,**kwargs))
                                def queue(paths,**kwargs):
                                    calls.append(dict(op="queue",paths=paths,**kwargs))
                                def stop(channel,**kwargs):
                                    state[channel]=None
                                    calls.append(dict(op="stop",channel=channel,**kwargs))
                                renpy.music.set_pause=pause;renpy.music.play=play;renpy.music.queue=queue;renpy.music.stop=stop
                                store.main_menu=main;store._mr_audio_snapshot["active"]=False
                                mr_on_enter()
                                during=state["ambient_paused"]
                                # Control audition state as if user selected or stopped then paused.
                                state["music"]=preview;state["music_paused"]=True if preview else False
                                mr_on_exit()
                                rows.append({"main_menu":main,"saved_music":saved,"preview":preview,
                                    "music_paused":music_paused,"ambient_paused":ambient_paused,
                                    "during_ambient_paused":during,"after":dict(state),"calls":calls})
        finally:
            for key,value in old.items():setattr(renpy.music,key,value)
            store.main_menu=old_main;store._mr_audio_snapshot.clear();store._mr_audio_snapshot.update(old_snapshot)
        with open(_ms_os.path.join(config.gamedir,"ui/music_room.rpy"),"rb") as f: checksum=_ms_hash.sha256(f.read()).hexdigest()
        result={"cases":rows,"source_sha256":{"ui/music_room.rpy":checksum},"runtime":renpy.version(),
            "savedir":config.savedir,"extra_savedirs":list(config.extra_savedirs),"save_persistent":config.save_persistent,
            "scope":"Actual original music-room entry/exit helpers with intercepted music API state. Not original mixer playback, queue implementation, timing, sound output or Vita execution."}
        with open(_ms_os.path.join(validation,"music-session-reference.json"),"w",encoding="utf-8") as f:_ms_json.dump(result,f,indent=2)

testsuite native_music_sessions:
    testcase original_entry_exit_states:
        pause until screen "main_menu" timeout 20.0
        run Function(_capture_music_sessions)
