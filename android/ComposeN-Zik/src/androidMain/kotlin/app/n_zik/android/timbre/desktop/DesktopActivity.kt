package app.n_zik.android.timbre.desktop

import android.Manifest
import android.content.*
import android.os.*
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.media3.common.util.UnstableApi
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

@UnstableApi
class DesktopActivity : ComponentActivity() {
    private lateinit var container: FrameLayout
    private var host: DesktopService? = null
    private var result: CompletableDeferred<Intent?>? = null
    private val pickerLock = Mutex()
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
            val service = (binder as DesktopService.LocalBinder).service
            host = service
            service.activity = this@DesktopActivity
            (service.web.parent as? ViewGroup)?.removeView(service.web)
            container.addView(service.web, ViewGroup.LayoutParams(-1, -1))
            openIntent(intent)
        }
        override fun onServiceDisconnected(name: ComponentName?) { host = null }
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        container = FrameLayout(this)
        setContentView(container)
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() { handleBack() }
        })
        ViewCompat.setOnApplyWindowInsetsListener(container) { view, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }
        val intent = Intent(this, DesktopService::class.java)
        startService(intent)
        bindService(intent, connection, BIND_AUTO_CREATE)
        if (Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 42)
    }
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openIntent(intent)
    }
    private fun openIntent(intent: Intent?) {
        val query=intent?.getStringExtra(Intent.EXTRA_TEXT) ?: intent?.dataString ?: return
        if(query.length>300)return
        val quoted=org.json.JSONObject.quote(query)
        host?.web?.evaluateJavascript("(()=>{let n=0;const t=setInterval(()=>{const a=window.timbre;if(a?.ready){clearInterval(t);a.searchInput($quoted);}else if(++n>100)clearInterval(t);},100);})()",null)
    }
    suspend fun pick(intent: Intent): Intent? = pickerLock.withLock {
        val deferred = CompletableDeferred<Intent?>()
        result = deferred
        try { startActivityForResult(intent, 71); deferred.await() }
        finally { result = null }
    }
    @Deprecated("Android result compatibility")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == 71) result?.complete(if (resultCode == RESULT_OK) data else null)
    }
    private fun handleBack() {
        host?.web?.evaluateJavascript("(()=>{const a=window.timbre;if(!a)return false;if(a.state.trackMenu){a.closeTrackMenu();return true;}if(a.state.npOpen||a.state.plPick||a.state.dialog){a.setState({npOpen:false,plPick:null,dialog:null});return true;}if(a.state.view!=='music'){a.setState({view:'music',musicTab:'Home'});return true;}return false;})()") { handled ->
            if (handled != "true") moveTaskToBack(true)
        }
    }
    override fun onDestroy() {
        result?.complete(null)
        host?.let { if (it.activity === this) it.activity = null }
        container.removeAllViews()
        unbindService(connection)
        super.onDestroy()
    }
}
