package io.github.veki34715create.stillwave;

import android.app.NotificationManager;
import android.content.ComponentName;
import android.content.Context;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import android.os.SystemClock;
import android.service.notification.NotificationListenerService;
import org.json.JSONException;
import org.json.JSONObject;

// Android requires an enabled listener for getActiveSessions. No notification
// callbacks or notification content are used. Only the visible screen polls.
public final class Follow extends NotificationListenerService {
    static String read(Context context) {
        ComponentName component = new ComponentName(context, Follow.class);
        try {
            if (!context.getSystemService(NotificationManager.class)
                    .isNotificationListenerAccessGranted(component)) return "{}";
            MediaSessionManager manager = context.getSystemService(MediaSessionManager.class);
            JSONObject paused = new JSONObject().put("allowed", true);
            for (MediaController controller : manager.getActiveSessions(component)) {
                String pkg = controller.getPackageName();
                boolean music = "com.google.android.apps.youtube.music".equals(pkg);
                if (!music && !"com.google.android.youtube".equals(pkg)) continue;
                PlaybackState state = controller.getPlaybackState();
                MediaMetadata meta = controller.getMetadata();
                if (state == null || meta == null) continue;
                boolean running = state.getState() == PlaybackState.STATE_PLAYING;
                if (!running && state.getState() != PlaybackState.STATE_PAUSED
                        && state.getState() != PlaybackState.STATE_BUFFERING) continue;
                String name = meta.getString(MediaMetadata.METADATA_KEY_TITLE);
                if (name == null || name.trim().isEmpty()) continue;
                String artist = meta.getString(MediaMetadata.METADATA_KEY_ARTIST);
                long position = state.getPosition();
                long duration = Math.max(0, meta.getLong(MediaMetadata.METADATA_KEY_DURATION));
                long stamp = state.getLastPositionUpdateTime();
                float speed = running ? state.getPlaybackSpeed() : 0;
                if (position >= 0 && stamp > 0)
                    position += Math.round((SystemClock.elapsedRealtime() - stamp) * (double)speed);
                JSONObject item = new JSONObject()
                    .put("allowed", true).put("source", music ? "YouTube Music" : "YouTube")
                    .put("name", name).put("artist", artist == null ? "" : artist)
                    .put("album", meta.getString(MediaMetadata.METADATA_KEY_ALBUM))
                    .put("duration", duration).put("position", position)
                    .put("playing", running).put("speed", speed);
                if (running) return item.toString();
                if (!paused.has("name")) paused = item;
            }
            return paused.toString();
        } catch (SecurityException denied) {
            return "{}";
        } catch (RuntimeException | JSONException unavailable) {
            return "{\"allowed\":true}";
        }
    }
}
