package io.github.veki34715create.stillwave;

import android.app.*;
import android.content.*;
import android.database.*;
import android.graphics.*;
import android.media.*;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.view.*;
import android.webkit.*;
import org.json.*;
import java.util.*;
import java.util.concurrent.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;

public final class MainActivity extends Activity {
    static final String ORIGIN="https://appassets.androidplatform.net";
    static final String REPO="https://github.com/veki34715-create/Stillwave";
    final ExecutorService worker=Executors.newSingleThreadExecutor();
    SharedPreferences prefs;
    WebView web;
    ValueCallback<Uri[]> lyricCallback;
    public void onCreate(Bundle b){
        super.onCreate(b);
        prefs=getSharedPreferences("phone",0);
        web=new WebView(this);
        web.setBackgroundColor(Color.rgb(17,17,25));
        getWindow().setStatusBarColor(Color.rgb(17,17,25));
        getWindow().setNavigationBarColor(Color.rgb(17,17,25));
        android.widget.FrameLayout frame=new android.widget.FrameLayout(this);
        frame.setBackgroundColor(Color.rgb(17,17,25));
        frame.addView(web);
        if(Build.VERSION.SDK_INT>=30){
            getWindow().setDecorFitsSystemWindows(false);
            frame.setOnApplyWindowInsetsListener((v,insets)->{
                Insets pad=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout()|WindowInsets.Type.ime());
                v.setPadding(pad.left,pad.top,pad.right,pad.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(frame);
        WebSettings settings=web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        web.addJavascriptInterface(new Controls(),"Stillwave");
        web.setWebViewClient(new WebViewClient(){
            public boolean shouldOverrideUrlLoading(WebView w,WebResourceRequest r){return true;}
            public WebResourceResponse shouldInterceptRequest(WebView w,WebResourceRequest r){
                Uri u=r.getUrl();
                String path=u.getPath();
                if(!"https".equals(u.getScheme())||path==null)return blocked();
                if(!"appassets.androidplatform.net".equals(u.getHost())){
                    if(!r.isForMainFrame()&&("zsflblkuqbcwhglrdnlu.supabase.co".equals(u.getHost())||"i.ytimg.com".equals(u.getHost())||"lh3.googleusercontent.com".equals(u.getHost())))return null;
                    return blocked();
                }
                try{
                    if(path.matches("/covers/[a-f0-9-]+.jpg"))
                        return new WebResourceResponse("image/jpeg",null,new FileInputStream(new File(getFilesDir(),path.substring(8))));
                    if(path.startsWith("/lyrics/")&&!r.isForMainFrame())return lyrics(u);
                    if(!path.matches("/[a-zA-Z0-9_./-]+")||path.contains(".."))return blocked();
                    String mime=path.endsWith(".js")?"application/javascript":path.endsWith(".css")?"text/css":path.endsWith(".woff2")?"font/woff2":"text/html";
                    return new WebResourceResponse(mime,"UTF-8",getAssets().open(path.substring(1)));
                }catch(Exception e){return blocked();}
            }
        });
        web.setWebChromeClient(new WebChromeClient(){
            @Override public boolean onShowFileChooser(WebView view,ValueCallback<Uri[]> callback,FileChooserParams params){
                if(lyricCallback!=null)lyricCallback.onReceiveValue(null);
                lyricCallback=callback;
                Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                startActivityForResult(i,2);return true;
            }
        });
        web.loadUrl(ORIGIN+"/index.html");
    }
    WebResourceResponse blocked(){return new WebResourceResponse("text/plain","utf-8",404,"Not found",Collections.emptyMap(),new ByteArrayInputStream(new byte[0]));}
    static String enc(String s){return Uri.encode(s==null?"":s);}
    WebResourceResponse lyrics(Uri u)throws Exception{
        String title=enc(u.getQueryParameter("title")),artist=enc(u.getQueryParameter("artist"));
        String url;
        switch(u.getPath()){
            case "/lyrics/lrc":url="https://lrclib.net/api/search?track_name="+title+"&artist_name="+artist;break;
            case "/lyrics/ttml":case "/lyrics/qq":
                url="https://api.betterlyrics.org/"+u.getLastPathSegment()+"/getLyrics?s="+title+"&a="+artist+"&al="+enc(u.getQueryParameter("album"))+"&d="+enc(u.getQueryParameter("duration"));break;
            default:return blocked();
        }
        HttpURLConnection conn=(HttpURLConnection)new URL(url).openConnection();
        conn.setConnectTimeout(5000);conn.setReadTimeout(7000);conn.setInstanceFollowRedirects(false);
        conn.setRequestProperty("User-Agent","Stillwave/1.5 ("+REPO+")");
        try(InputStream in=conn.getInputStream();ByteArrayOutputStream bytes=new ByteArrayOutputStream()){
            byte[] buf=new byte[8192];int n;
            while((n=in.read(buf))!=-1){if(bytes.size()+n>1500000)return blocked();bytes.write(buf,0,n);}
            return new WebResourceResponse("application/json","UTF-8",new ByteArrayInputStream(bytes.toByteArray()));
        }finally{conn.disconnect();}
    }
    void emit(String event){runOnUiThread(()->{if(web!=null)web.evaluateJavascript("window.dispatchEvent(new Event('"+event+"'))",null);});}
    void open(String url){runOnUiThread(()->{try{startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse(url)));}catch(ActivityNotFoundException e){emit("noBrowser");}});}
    final class Controls {
        @JavascriptInterface public String follow(){return Follow.read(MainActivity.this);}
        @JavascriptInterface public void followSettings(){
            runOnUiThread(()->{
                try {startActivity(new Intent(android.provider.Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));}
                catch(ActivityNotFoundException e){emit("noSettings");}
            });
        }
        @JavascriptInterface public String library(){return prefs.getString("songs","[]");}
        @JavascriptInterface public String state(){return Player.snapshot;}
        @JavascriptInterface public boolean starDismissed(){return prefs.getBoolean("starDismissed",false);}
        @JavascriptInterface public void dismissStar(){prefs.edit().putBoolean("starDismissed",true).commit();}
        @JavascriptInterface public void github(boolean release){open(REPO+(release?"/releases/latest":""));}
        @JavascriptInterface public void online(String id){if(id.matches("[a-zA-Z0-9_-]{11}"))open("https://music.youtube.com/watch?v="+id);}
        @JavascriptInterface public void search(String q){if(q.length()<=200)open("https://music.youtube.com/search?q="+enc(q));}
        @JavascriptInterface public void choose(){
            runOnUiThread(()->{
                Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("audio/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION|Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
                startActivityForResult(i,1);
            });
        }
        @JavascriptInterface public void start(String ids,int at){
            try{
                JSONArray list=new JSONArray(ids),songs=new JSONArray(library()),order=new JSONArray();
                Map<String,JSONObject> byId=new HashMap<>();
                for(int i=0;i<songs.length();i++){JSONObject t=songs.getJSONObject(i);byId.put(t.getString("id"),t);}
                for(int i=0;i<list.length();i++){JSONObject t=byId.get(list.getString(i));if(t==null)return;order.put(t);}
                if(at<0||at>=order.length())return;
                prefs.edit().putString("order",order.toString()).apply();
                runOnUiThread(()->startForegroundService(new Intent(MainActivity.this,Player.class).setAction("start").putExtra("index",at)));
            }catch(Exception e){emit("unavailable");}
        }
        @JavascriptInterface public void command(String cmd,double value){
            runOnUiThread(()->{if(Player.current!=null)Player.current.command(cmd,value);});
        }
        @JavascriptInterface public void remove(String id){
            worker.execute(()->{
                try{
                    JSONArray songs=new JSONArray(library());
                    for(int i=0;i<songs.length();i++){
                        JSONObject t=songs.getJSONObject(i);
                        if(!id.equals(t.getString("id")))continue;
                        try{getContentResolver().releasePersistableUriPermission(Uri.parse(t.getString("uri")),Intent.FLAG_GRANT_READ_URI_PERMISSION);}catch(Exception ignored){}
                        new File(getFilesDir(),t.getString("id")+".jpg").delete();
                        songs.remove(i);prefs.edit().putString("songs",songs.toString()).apply();emit("library");break;
                    }
                }catch(Exception e){emit("unavailable");}
            });
        }
    }
    String field(MediaMetadataRetriever m,int k,String fallback){
        String s=m.extractMetadata(k);return s==null||s.trim().isEmpty()?fallback:s;
    }
    void add(List<Uri> uris){
        boolean failed=false;
        try{
            JSONArray songs=new JSONArray(prefs.getString("songs","[]"));
            Set<String> seen=new HashSet<>();
            for(int i=0;i<songs.length();i++)seen.add(songs.getJSONObject(i).getString("uri"));
            for(Uri uri:uris){
                if(uri==null||!"content".equals(uri.getScheme())||!seen.add(uri.toString()))continue;
                MediaMetadataRetriever m=new MediaMetadataRetriever();
                try{
                    getContentResolver().takePersistableUriPermission(uri,Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    m.setDataSource(this,uri);
                    String filename="Track";
                    try(Cursor c=getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){
                        if(c!=null&&c.moveToFirst())filename=c.getString(0).replaceFirst("\\.[^.]+$","");
                    }
                    String id=UUID.randomUUID().toString();
                    JSONObject t=new JSONObject().put("id",id).put("uri",uri.toString())
                        .put("name",field(m,MediaMetadataRetriever.METADATA_KEY_TITLE,filename))
                        .put("artist",field(m,MediaMetadataRetriever.METADATA_KEY_ARTIST,"Unknown artist"))
                        .put("album",field(m,MediaMetadataRetriever.METADATA_KEY_ALBUM,""))
                        .put("duration",field(m,MediaMetadataRetriever.METADATA_KEY_DURATION,"0"));
                    byte[] data=m.getEmbeddedPicture();
                    if(data!=null)try(FileOutputStream file=openFileOutput(id+".jpg",MODE_PRIVATE)){
                        BitmapFactory.Options opts=new BitmapFactory.Options();
                        opts.inSampleSize=1;opts.inJustDecodeBounds=true;BitmapFactory.decodeByteArray(data,0,data.length,opts);
                        while(Math.max(opts.outWidth,opts.outHeight)/opts.inSampleSize>800)opts.inSampleSize*=2;
                        opts.inJustDecodeBounds=false;
                        Bitmap bmp=BitmapFactory.decodeByteArray(data,0,data.length,opts);
                        if(bmp!=null){bmp.compress(Bitmap.CompressFormat.JPEG,87,file);bmp.recycle();t.put("img","/covers/"+id+".jpg");}
                    }catch(Exception ignored){}
                    songs.put(t);
                }catch(Exception e){failed=true;try{getContentResolver().releasePersistableUriPermission(uri,Intent.FLAG_GRANT_READ_URI_PERMISSION);}catch(Exception ignored){}}
                finally{try{m.release();}catch(Exception ignored){}}
            }
            prefs.edit().putString("songs",songs.toString()).apply();
        }catch(Exception e){failed=true;}
        emit("library");if(failed)emit("unavailable");
    }
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        if(request==2&&lyricCallback!=null){
            Uri uri=result==RESULT_OK&&data!=null?data.getData():null;
            lyricCallback.onReceiveValue(uri!=null&&"content".equals(uri.getScheme())?new Uri[]{uri}:null);lyricCallback=null;
        }else if(request==1&&result==RESULT_OK&&data!=null){
            List<Uri> uris=new ArrayList<>();
            if(data.getClipData()!=null){ClipData c=data.getClipData();for(int i=0;i<c.getItemCount();i++)uris.add(c.getItemAt(i).getUri());}
            else uris.add(data.getData());
            emit("adding");worker.execute(()->add(uris));
        }
    }
    @Override public void onBackPressed(){web.evaluateJavascript("window.goBack?.() || false",v->{if(!"true".equals(v))moveTaskToBack(true);});}
    @Override protected void onDestroy(){
        worker.shutdown();if(lyricCallback!=null)lyricCallback.onReceiveValue(null);
        web.removeJavascriptInterface("Stillwave");web.destroy();web=null;super.onDestroy();
    }
}
