/* Compile-only independent check against the pinned public NDK r26 headers.
 * The host compiler is not executing Android code; LP64 offsets are shared.
 * Disable only the Clang Android deprecation annotation for GCC.
 */
#define SL_API_DEPRECATED(level)
#include <stddef.h>
#include "OpenSLES_Android.h"
_Static_assert(sizeof(void *) == 8, "LP64");
_Static_assert(sizeof(struct SLInterfaceID_) == 16, "IID layout");
_Static_assert(sizeof(SLObjectItf) == 8, "interface pointer");
_Static_assert(sizeof(struct SLObjectItf_) == 80, "object table");
_Static_assert(offsetof(struct SLObjectItf_, GetState) == 16, "object state slot");
_Static_assert(offsetof(struct SLObjectItf_, GetInterface) == 24, "object interface slot");
_Static_assert(offsetof(struct SLObjectItf_, Destroy) == 48, "object destroy slot");
_Static_assert(sizeof(struct SLEngineItf_) == 120, "engine table");
_Static_assert(offsetof(struct SLEngineItf_, CreateAudioPlayer) == 16, "player slot");
_Static_assert(offsetof(struct SLEngineItf_, CreateOutputMix) == 56, "mix slot");
_Static_assert(sizeof(struct SLPlayItf_) == 96, "play table");
_Static_assert(offsetof(struct SLPlayItf_, GetPosition) == 24, "position slot");
_Static_assert(sizeof(struct SLAndroidSimpleBufferQueueItf_) == 32, "queue table");
_Static_assert(offsetof(struct SLAndroidSimpleBufferQueueItf_, RegisterCallback) == 24, "queue callback slot");
_Static_assert(sizeof(SLDataFormat_PCM) == 28, "PCM format");
_Static_assert(sizeof(SLDataLocator_AndroidSimpleBufferQueue) == 8, "queue locator");
_Static_assert(sizeof(SLAndroidSimpleBufferQueueState) == 8, "queue state");
_Static_assert(sizeof(SLDataLocator_OutputMix) == 16, "output locator");
_Static_assert(offsetof(SLDataLocator_OutputMix, outputMix) == 8, "output locator pointer");
_Static_assert(sizeof(SLDataSource) == 16 && sizeof(SLDataSink) == 16, "source/sink pointers");
_Static_assert(SL_DATALOCATOR_ANDROIDSIMPLEBUFFERQUEUE == 0x800007bd, "Android locator");
_Static_assert(SL_SAMPLINGRATE_48 == 48000000, "milliHz");
_Static_assert(SL_DATAFORMAT_PCM == 2 && SL_DATALOCATOR_OUTPUTMIX == 4, "types");
_Static_assert(SL_PCMSAMPLEFORMAT_FIXED_16 == 16 && SL_BYTEORDER_LITTLEENDIAN == 2, "PCM bits and endian");
_Static_assert((SL_SPEAKER_FRONT_LEFT | SL_SPEAKER_FRONT_RIGHT) == 3, "stereo mask");
_Static_assert(SL_RESULT_BUFFER_INSUFFICIENT == 7 && SL_RESULT_FEATURE_UNSUPPORTED == 12, "error results");
_Static_assert(SL_PLAYSTATE_STOPPED == 1 && SL_PLAYSTATE_PAUSED == 2 && SL_PLAYSTATE_PLAYING == 3, "play state");
