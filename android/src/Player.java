package io.github.veki34715create.stillwave;

import android.app.*;
import android.content.*;
import android.media.*;
import android.media.session.*;
import android.net.Uri;
import android.os.*;
import org.json.*;
import java.util.*;

public final class Player extends Service {
    static volatile String snapshot="{}";
    static Player current;
    final Handler handler=new Handler(Looper.getMainLooper());
    MediaSession session;
    MediaPlayer mp;
    AudioManager audio;
    AudioFocusRequest focus;
    NotificationManager notifications;
    AudioAttributes attrs;
    final ArrayList<JSONObject> queue=new ArrayList<>();
    int index,repeat,failed;
    boolean ready,planned,resume,shuffle;
    float speed=1;
    long until;
    String error="";
    static final String CHANNEL="playback";
    @Override public IBinder onBind(Intent intent){return null;}
    JSONObject track(){return queue.get(index);}
    final Runnable tick=new Runnable(){
        public void run(){
            publish(false);
            if(ready&&mp.isPlaying())handler.postDelayed(this,300);
        }
    };
    final Runnable sleep=()->{until=0;pause();};
    final BroadcastReceiver noisy=new BroadcastReceiver(){
        public void onReceive(Context c,Intent i){pause();}
    };
    @Override public void onCreate(){
        current=this;
        audio=getSystemService(AudioManager.class);
        attrs=new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build();
        focus=new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(attrs).setOnAudioFocusChangeListener(change->{
            if(change==AudioManager.AUDIOFOCUS_GAIN){if(resume)play();}
            else if(change!=AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK){
                boolean was=planned;pause();resume=was&&change==AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
            }
        }).build();
        notifications=getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(new NotificationChannel(CHANNEL,"Music",NotificationManager.IMPORTANCE_LOW));
        session=new MediaSession(this,"Stillwave");
        session.setCallback(new MediaSession.Callback(){
            public void onPlay(){play();}
            public void onPause(){pause();}
            public void onStop(){stopSelf();}
            public void onSkipToNext(){skip(1);}
            public void onSkipToPrevious(){skip(-1);}
            public void onSeekTo(long at){seek(at);}
        });
        session.setActive(true);
        IntentFilter filter=new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if(Build.VERSION.SDK_INT>=33)registerReceiver(noisy,filter,RECEIVER_NOT_EXPORTED);
        else registerReceiver(noisy,filter);
    }
    PendingIntent action(String name){
        return PendingIntent.getService(this,0,new Intent(this,Player.class).setAction(name),PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
    }
    Notification notice(){
        JSONObject t=track();
        return new Notification.Builder(this,CHANNEL).setSmallIcon(R.drawable.wave)
            .setContentTitle(t.optString("name")).setContentText(t.optString("artist"))
            .setContentIntent(PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE))
            .setOnlyAlertOnce(true).setOngoing(planned).setDeleteIntent(action("close"))
            .addAction(android.R.drawable.ic_media_previous,"Previous",action("prev"))
            .addAction(planned?android.R.drawable.ic_media_pause:android.R.drawable.ic_media_play,planned?"Pause":"Play",action("toggle"))
            .addAction(android.R.drawable.ic_media_next,"Next",action("next"))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0,1,2)).build();
    }
    void publish(boolean changed){
        if(queue.isEmpty())return;
        long pos=ready?mp.getCurrentPosition():0;
        long length=ready?mp.getDuration():0;
        boolean playing=ready&&mp.isPlaying();
        try{
            snapshot=new JSONObject().put("id",track().optString("id")).put("position",pos).put("duration",length).put("playing",playing).put("loading",planned&&!ready).put("loop",repeat).put("shuffle",shuffle).put("speed",speed).put("until",until).put("error",error).put("index",index).toString();
        }catch(JSONException ignored){}
        if(!changed)return;
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE,track().optString("name")).putString(MediaMetadata.METADATA_KEY_ARTIST,track().optString("artist")).putLong(MediaMetadata.METADATA_KEY_DURATION,length).build());
        session.setPlaybackState(new PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY|PlaybackState.ACTION_PAUSE|PlaybackState.ACTION_PLAY_PAUSE|PlaybackState.ACTION_SEEK_TO|PlaybackState.ACTION_SKIP_TO_NEXT|PlaybackState.ACTION_SKIP_TO_PREVIOUS|PlaybackState.ACTION_STOP).setState(playing?PlaybackState.STATE_PLAYING:planned?PlaybackState.STATE_BUFFERING:PlaybackState.STATE_PAUSED,pos,playing?speed:0).build());
        if(planned)startForeground(11,notice());
        else {stopForeground(STOP_FOREGROUND_DETACH); notifications.notify(11,notice());}
    }
    public int onStartCommand(Intent intent,int flags,int startId){
        if(intent==null)return START_NOT_STICKY;
        String cmd=intent.getAction();
        if("start".equals(cmd)){
            try{
                JSONArray order=new JSONArray(getSharedPreferences("phone",0).getString("order","[]"));
                int selected=intent.getIntExtra("index",0);
                if(order.length()==0||selected<0||selected>=order.length()){stopSelf();return START_NOT_STICKY;}
                queue.clear();
                for(int i=0;i<order.length();i++)queue.add(order.getJSONObject(i));
                index=selected;failed=0;load();
            }catch(Exception e){stopSelf();}
        }else if(queue.isEmpty()||"close".equals(cmd))stopSelf();
        else command(cmd,0);
        return START_NOT_STICKY;
    }
    void command(String cmd,double value){
        if(queue.isEmpty())return;
        switch(cmd){
            case "toggle":if(planned)pause();else play();break;
            case "next":skip(1);break;
            case "prev":if(ready&&mp.getCurrentPosition()>4000)seek(0);else skip(-1);break;
            case "seek":seek((long)value);break;
            case "repeat":repeat=(repeat+1)%3;break;
            case "shuffle":shuffle=!shuffle;break;
            case "speed":speed=(float)Math.max(.5,Math.min(2,value));if(ready&&planned)applySpeed();break;
            case "sleep":handler.removeCallbacks(sleep);until=0;if(value>0){long delay=(long)value*60000;until=System.currentTimeMillis()+delay;handler.postDelayed(sleep,delay);}break;
            case "close":stopSelf();return;
        }
        publish(true);
    }
    void load(){
        handler.removeCallbacks(tick);
        if(mp!=null)mp.release();
        mp=new MediaPlayer();ready=false;planned=true;resume=false;error="";
        publish(true);
        try{
            mp.setWakeMode(this,PowerManager.PARTIAL_WAKE_LOCK);
            mp.setAudioAttributes(attrs);
            mp.setDataSource(this,Uri.parse(track().getString("uri")));
            mp.setOnPreparedListener(p->{if(mp==p){ready=true;failed=0;if(planned)play();else publish(true);}});
            mp.setOnSeekCompleteListener(p->{if(p==mp)publish(true);});
            mp.setOnCompletionListener(p->{if(p!=mp)return;
                if(repeat==2){seek(0);play();}
                else if(index+1<queue.size()||repeat==1||shuffle)skip(1);
                else {pause();seek(0);}
            });
            mp.setOnErrorListener((p,a,b)->{if(p==mp)unavailable();return true;});
            mp.prepareAsync();
        }catch(Exception e){unavailable();}
    }
    void unavailable(){
        ready=false;planned=false;error="Can't open this file. Select it again in Library.";publish(true);
        if(++failed<queue.size()&&index+1<queue.size()){
            MediaPlayer prev=mp;
            handler.postDelayed(()->{if(mp==prev&&!ready&&!planned)skip(1);},1200);
        }
    }
    void skip(int direction){
        int n=queue.size();
        if(direction>0&&shuffle&&n>1)direction=1+new Random().nextInt(n-1);
        index=(index+direction+n)%n;load();
    }
    void applySpeed(){try{mp.setPlaybackParams(mp.getPlaybackParams().setSpeed(speed));}catch(Exception ignored){speed=1;}}
    void play(){
        if(queue.isEmpty())return;
        if(!ready){if(!error.isEmpty())load();else planned=true;return;}
        resume=false;
        if(audio.requestAudioFocus(focus)!=AudioManager.AUDIOFOCUS_REQUEST_GRANTED){planned=false;error="Audio is busy. Tap play to retry.";publish(true);return;}
        try{planned=true;error="";mp.start();applySpeed();publish(true);handler.removeCallbacks(tick);handler.post(tick);}catch(Exception e){unavailable();}
    }
    void pause(){
        resume=false;planned=false;handler.removeCallbacks(tick);
        if(ready&&mp.isPlaying())mp.pause();
        publish(true);
    }
    void seek(long value){
        if(ready)mp.seekTo(Math.max(0,Math.min(mp.getDuration(),value)),MediaPlayer.SEEK_CLOSEST);
    }
    public void onDestroy(){
        current=null;snapshot="{}";
        handler.removeCallbacksAndMessages(null);unregisterReceiver(noisy);
        if(mp!=null)mp.release();
        session.release();audio.abandonAudioFocusRequest(focus);notifications.cancel(11);super.onDestroy();
    }
}
