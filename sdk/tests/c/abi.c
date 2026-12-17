#define _POSIX_C_SOURCE 200809L

#include <rikka/rikka.h>

#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

static int failures;

#define CHECK(condition)                                                                   \
    do {                                                                                   \
        if (!(condition)) {                                                                \
            fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__, #condition); \
            failures++;                                                                    \
        }                                                                                  \
    } while (0)

static bool owned(rk_string string, const char *expected) {
    bool equal = string.length == strlen(expected) && memcmp(string.data, expected, string.length) == 0 &&
                 string.data[string.length] == '\0';
    rk_string_free(string);
    return equal;
}

static void count_destroy(void *userdata) {
    (*(int *)userdata)++;
}

static void declare_nothing(rk_view *view, void *userdata) {
    (void)view;
    (void)userdata;
}

static void ignore(rk_context *context, void *userdata) {
    (void)context;
    (void)userdata;
}

static void version_matches_header(void) {
    CHECK(rk_version() == RK_HEADER_VERSION);
    CHECK(rk_last_error().length == 0);
}

static void text_round_trips_utf8(void) {
    const char bytes[] = "日本語 text, not terminated here";
    rk_str prefix = {bytes, strlen("日本語 text")};
    rk_text_document *document = rk_text_document_new(prefix);
    CHECK(owned(rk_text_document_text(document), "日本語 text"));
    CHECK(rk_text_document_length(document) == strlen("日本語 text"));

    rk_text_document_set_text(document, rk_cstr("terminated ✓"));
    CHECK(owned(rk_text_document_text(document), "terminated ✓"));

    rk_str empty = {NULL, 0};
    rk_text_document_set_text(document, empty);
    CHECK(rk_text_document_length(document) == 0);
    rk_text_document_unref(document);
}

static void document_tracks_edits_and_undo(void) {
    rk_text_document *document = rk_text_document_new(RK_STR("first"));
    CHECK(!rk_text_document_is_modified(document));
    CHECK(!rk_text_document_can_undo(document));

    uint64_t before = rk_text_document_revision(document);
    rk_text_document_set_text(document, RK_STR("second"));
    CHECK(rk_text_document_revision(document) != before);
    CHECK(rk_text_document_is_modified(document));
    CHECK(rk_text_document_can_undo(document));

    CHECK(rk_text_document_undo(document));
    CHECK(owned(rk_text_document_text(document), "first"));
    CHECK(rk_text_document_can_redo(document));
    CHECK(rk_text_document_redo(document));
    CHECK(owned(rk_text_document_text(document), "second"));

    rk_text_document_mark_saved(document);
    CHECK(!rk_text_document_is_modified(document));

    rk_text_document_reset(document, RK_STR("fresh"));
    CHECK(!rk_text_document_can_undo(document));
    CHECK(!rk_text_document_undo(document));
    CHECK(owned(rk_text_document_text(document), "fresh"));

    rk_text_document *kept = rk_text_document_ref(document);
    CHECK(kept == document);
    rk_text_document_unref(document);
    CHECK(owned(rk_text_document_text(kept), "fresh"));
    rk_text_document_unref(kept);
}

static void document_insert_replaces_selection(void) {
    rk_text_document *document = rk_text_document_new(RK_STR("old"));
    rk_text_document_select_all(document);
    CHECK(owned(rk_text_document_selected_text(document), "old"));
    rk_text_document_insert(document, RK_STR("new"));
    CHECK(owned(rk_text_document_text(document), "new"));
    CHECK(owned(rk_text_document_selected_text(document), ""));
    rk_text_document_unref(document);
}

static void releasing_null_does_nothing(void) {
    rk_string nothing = {NULL, 0};
    rk_string_free(nothing);
    rk_app_free(NULL);
    rk_window_builder_free(NULL);
    rk_file_chooser_free(NULL);
    rk_window_unref(NULL);
    rk_image_unref(NULL);
    rk_sound_unref(NULL);
    rk_sound_tags_unref(NULL);
    rk_video_unref(NULL);
    rk_text_document_unref(NULL);
    CHECK(rk_image_ref(NULL) == NULL);
}

static void builders_release_their_closures(void) {
    int destroyed = 0;
    rk_window_builder *alone = rk_window_builder_new(declare_nothing, &destroyed, count_destroy);
    rk_window_builder_on_start(alone, ignore, &destroyed, count_destroy);
    rk_window_builder_add_shortcut(alone, 's', RK_MODIFIER_CONTROL, ignore, &destroyed, count_destroy);
    CHECK(destroyed == 0);
    rk_window_builder_free(alone);
    CHECK(destroyed == 3);

    rk_app *app = rk_app_new(RK_STR("org.rikka.sdk.test"));
    rk_app_add_window(app, rk_window_builder_new(declare_nothing, &destroyed, count_destroy));
    rk_app_add_window(app, rk_window_builder_new(declare_nothing, &destroyed, count_destroy));
    CHECK(destroyed == 3);
    rk_app_free(app);
    CHECK(destroyed == 5);
}

static void running_without_a_display_fails_cleanly(void) {
    int destroyed = 0;
    rk_app *app = rk_app_new(RK_STR("org.rikka.sdk.test"));
    rk_window_builder *builder = rk_window_builder_new(declare_nothing, &destroyed, count_destroy);
    rk_window_builder_set_title(builder, RK_STR("Never shown"));
    rk_app_add_window(app, builder);
    rk_status status = rk_app_run(app);
    CHECK(status == RK_STATUS_NO_DISPLAY);
    CHECK(rk_last_error().length > 0);
    CHECK(destroyed == 1);
}

static void images_copy_their_input(void) {
    uint8_t pixels[2 * 3 * 4];
    memset(pixels, 0x7f, sizeof pixels);
    rk_image *rgba = rk_image_new_rgba(2, 3, pixels, sizeof pixels);
    memset(pixels, 0, sizeof pixels);
    rk_image *kept = rk_image_ref(rgba);
    CHECK(kept == rgba);
    rk_image_unref(rgba);
    rk_image_unref(kept);

    const uint8_t encoded[] = {0x89, 'P', 'N', 'G'};
    rk_image_unref(rk_image_new_encoded(encoded, sizeof encoded));
    rk_image_unref(rk_image_new_file(RK_STR("/nonexistent.png")));
}

static bool mentions(rk_string string, const char *expected) {
    bool found = string.length > 0 && strstr(string.data, expected) != NULL;
    rk_string_free(string);
    return found;
}

static bool last_error_mentions(const char *expected) {
    rk_str error = rk_last_error();
    char copy[512] = {0};
    memcpy(copy, error.data, error.length < sizeof copy - 1 ? error.length : sizeof copy - 1);
    return strstr(copy, expected) != NULL;
}

static void missing_media_fails_at_once(void) {
    rk_sound *sound = rk_sound_new(RK_STR("/nonexistent.ogg"));
    CHECK(rk_sound_state(sound) == RK_PLAYBACK_STATE_FAILED);
    CHECK(mentions(rk_sound_error_message(sound), "/nonexistent.ogg"));
    rk_sound_play(sound);
    CHECK(!rk_sound_is_playing(sound));
    CHECK(rk_sound_state(sound) == RK_PLAYBACK_STATE_FAILED);
    CHECK(rk_sound_position(sound) == 0);
    CHECK(rk_sound_duration(sound) == 0);
    rk_sound_unref(sound);

    rk_video *video = rk_video_new(RK_STR("/nonexistent.webm"));
    CHECK(rk_video_state(video) == RK_PLAYBACK_STATE_FAILED);
    CHECK(mentions(rk_video_error_message(video), "/nonexistent.webm"));
    rk_video_play(video);
    CHECK(!rk_video_is_playing(video));
    CHECK(rk_video_width(video) == 0 && rk_video_height(video) == 0);
    rk_video_unref(video);
}

typedef struct {
    unsigned char data[1024];
    size_t length;
} bytes;

static void put(bytes *out, const void *data, size_t length) {
    memcpy(out->data + out->length, data, length);
    out->length += length;
}

static void put_be(bytes *out, uint64_t value, int width) {
    for (int shift = (width - 1) * 8; shift >= 0; shift -= 8) {
        out->data[out->length++] = (unsigned char)(value >> shift);
    }
}

static void put_le32(bytes *out, uint32_t value) {
    for (int shift = 0; shift < 32; shift += 8) {
        out->data[out->length++] = (unsigned char)(value >> shift);
    }
}

static void put_block(bytes *out, int type, bool last, const bytes *body) {
    put_be(out, (uint64_t)(last ? 0x80 : 0) | (uint64_t)type, 1);
    put_be(out, body->length, 3);
    put(out, body->data, body->length);
}

static void put_comment(bytes *out, const char *comment) {
    put_le32(out, (uint32_t)strlen(comment));
    put(out, comment, strlen(comment));
}

static void write_tagged_flac(const char *path) {
    static const unsigned char png[] = {
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
        0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
        0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
        0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
        0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    };
    static const char *comments[] = {
        "TITLE=Song", "ARTIST=One", "ARTIST=Two", "ALBUM=Record", "ALBUMARTIST=Band", "TRACKNUMBER=3",
    };
    bytes file = {.length = 0};
    put(&file, "fLaC", 4);

    bytes info = {.length = 0};
    put_be(&info, 4096, 2);
    put_be(&info, 4096, 2);
    put_be(&info, 0, 3);
    put_be(&info, 0, 3);
    put_be(&info, (uint64_t)44100 << 44 | (uint64_t)1 << 41 | (uint64_t)15 << 36 | 88200, 8);
    put_be(&info, 0, 8);
    put_be(&info, 0, 8);
    put_block(&file, 0, false, &info);

    bytes comment = {.length = 0};
    put_comment(&comment, "rikka");
    put_le32(&comment, sizeof comments / sizeof *comments);
    for (size_t index = 0; index < sizeof comments / sizeof *comments; index++) {
        put_comment(&comment, comments[index]);
    }
    put_block(&file, 4, false, &comment);

    bytes picture = {.length = 0};
    put_be(&picture, 3, 4);
    put_be(&picture, strlen("image/png"), 4);
    put(&picture, "image/png", strlen("image/png"));
    put_be(&picture, 0, 4);
    put_be(&picture, 1, 4);
    put_be(&picture, 1, 4);
    put_be(&picture, 32, 4);
    put_be(&picture, 0, 4);
    put_be(&picture, sizeof png, 4);
    put(&picture, png, sizeof png);
    put_block(&file, 6, true, &picture);

    FILE *stream = fopen(path, "wb");
    CHECK(stream != NULL);
    CHECK(fwrite(file.data, 1, file.length, stream) == file.length);
    CHECK(fclose(stream) == 0);
}

static void sound_tags_read_titles_artists_and_covers(void) {
    char path[512];
    snprintf(path, sizeof path, "%s/tagged.flac", getenv("TEST_TMPDIR"));
    write_tagged_flac(path);

    rk_sound_tags *tags = rk_sound_tags_new(rk_cstr(path), 64);
    CHECK(owned(rk_sound_tags_error_message(tags), ""));
    CHECK(owned(rk_sound_tags_title(tags), "Song"));
    CHECK(owned(rk_sound_tags_artist(tags), "One, Two"));
    CHECK(owned(rk_sound_tags_album(tags), "Record"));
    CHECK(owned(rk_sound_tags_album_artist(tags), "Band"));
    CHECK(rk_sound_tags_track_number(tags) == 3);
    CHECK(rk_sound_tags_duration(tags) == 2.0);
    CHECK(rk_sound_tags_has_cover(tags));
    rk_image *cover = rk_sound_tags_cover(tags);
    CHECK(cover != NULL);
    rk_image_unref(cover);
    rk_sound_tags_unref(tags);

    rk_sound_tags *without_cover = rk_sound_tags_new(rk_cstr(path), 0);
    CHECK(owned(rk_sound_tags_title(without_cover), "Song"));
    CHECK(!rk_sound_tags_has_cover(without_cover));
    rk_sound_tags_unref(without_cover);

    rk_sound_tags *missing = rk_sound_tags_new(RK_STR("/nonexistent.flac"), 64);
    CHECK(mentions(rk_sound_tags_error_message(missing), "/nonexistent.flac"));
    CHECK(owned(rk_sound_tags_title(missing), ""));
    CHECK(rk_sound_tags_duration(missing) == 0);
    CHECK(!rk_sound_tags_has_cover(missing));
    rk_sound_tags_unref(missing);
}

static void opening_rejects_what_cannot_be_opened(void) {
    CHECK(rk_open_url(RK_STR("example.org")) == RK_STATUS_FAILED);
    CHECK(last_error_mentions("`example.org` is not an absolute URL"));
    CHECK(rk_open_url(RK_STR("https://example.org/a b")) == RK_STATUS_FAILED);
    CHECK(rk_open_file(RK_STR("/nonexistent/picture.png")) == RK_STATUS_FAILED);
    CHECK(last_error_mentions("/nonexistent/picture.png"));
}

static const char SETTINGS_MANIFEST[] = "id = \"org.rikka.sdk.Settings\"\n"
                                        "name = \"Settings test\"\n"
                                        "[[settings]]\n"
                                        "key = \"font_size\"\n"
                                        "default = 14\n"
                                        "minimum = 8\n"
                                        "maximum = 72\n";

static void settings_keep_values_within_their_range(void) {
    rk_app *app = rk_app_new_manifest(rk_cstr(SETTINGS_MANIFEST));
    rk_settings *settings = rk_app_settings(app);
    CHECK(rk_settings_get_int(settings, RK_STR("font_size")) == 14);
    CHECK(rk_settings_set_int(settings, RK_STR("font_size"), 20) == RK_STATUS_OK);
    CHECK(rk_settings_get_int(settings, RK_STR("font_size")) == 20);
    CHECK(rk_settings_set_int(settings, RK_STR("font_size"), 200) == RK_STATUS_INVALID);
    CHECK(rk_settings_get_int(settings, RK_STR("font_size")) == 20);
    CHECK(rk_settings_reset(settings, RK_STR("font_size")) == RK_STATUS_OK);
    CHECK(rk_settings_get_int(settings, RK_STR("font_size")) == 14);
    CHECK(!rk_settings_is_locked(settings, RK_STR("font_size")));
    rk_settings_unref(settings);
    rk_app_free(app);
}

static void messages_translate_in_the_chosen_language(void) {
    rk_app *app = rk_app_new(RK_STR("org.rikka.sdk.test"));
    rk_app_add_catalog(app, RK_STR("en.toml"),
                       RK_STR("greeting = \"Hello, {name}\"\n"
                              "files = \"{count, plural, one {# file} other {# files}}\"\n"));
    rk_app_add_catalog(app, RK_STR("ja.toml"),
                       RK_STR("greeting = \"こんにちは、{name}\"\n"
                              "files = \"{count, plural, other {# 件}}\"\n"));
    rk_set_language(RK_STR("en"));
    CHECK(owned(rk_language(), "en"));
    rk_message_args *args = rk_message_args_new();
    rk_message_args_set_text(args, RK_STR("name"), RK_STR("Rikka"));
    rk_message_args_set_int(args, RK_STR("count"), 1200);
    CHECK(owned(rk_tr_with(RK_STR("greeting"), args), "Hello, Rikka"));
    CHECK(owned(rk_tr_with(RK_STR("files"), args), "1,200 files"));
    CHECK(owned(rk_tr(RK_STR("missing.key")), "missing.key"));
    rk_set_language(RK_STR("ja-JP"));
    CHECK(owned(rk_language(), "ja"));
    CHECK(owned(rk_tr_with(RK_STR("files"), args), "1,200 件"));
    rk_set_language(RK_STR("en"));
    rk_message_args_free(args);
    rk_app_free(app);
}

static void numbers_and_lists_follow_the_language(void) {
    CHECK(owned(rk_format_number(1234.5, 0, 2), "1,234.5"));
    CHECK(owned(rk_format_number(2, 2, 2), "2.00"));
    CHECK(owned(rk_format_integer(-1234567), "-1,234,567"));
    CHECK(owned(rk_format_percent(0.25, 0), "25%"));
    CHECK(owned(rk_format_currency(9.5, RK_STR("USD")), "$9.50"));
    CHECK(owned(rk_format_bytes(1536, RK_BYTE_UNITS_BINARY), "1.5\xc2\xa0KiB"));
    CHECK(owned(rk_format_duration(3723000, RK_DURATION_STYLE_DIGITAL), "1:02:03"));
    rk_text_list *list = rk_text_list_new();
    rk_text_list_append(list, RK_STR("apples"));
    rk_text_list_append(list, RK_STR("pears"));
    rk_text_list_append(list, RK_STR("plums"));
    CHECK(owned(rk_text_list_format(list, RK_LIST_STYLE_CONJUNCTION), "apples, pears, and plums"));
    CHECK(owned(rk_text_list_format(list, RK_LIST_STYLE_DISJUNCTION), "apples, pears, or plums"));
    rk_text_list_free(list);
}

static void credentials_without_a_keyring_say_why(void) {
    rk_app *app = rk_app_new(RK_STR("org.rikka.sdk.test"));
    rk_credentials *credentials = rk_app_credentials(app);
    rk_credential *credential = rk_credentials_lookup(credentials, RK_STR("account"));
    CHECK(!rk_credential_found(credential));
    rk_string reason = rk_credential_error_message(credential);
    CHECK(reason.length > 0);
    rk_string_free(reason);
    CHECK(rk_credentials_store(credentials, RK_STR("account"), RK_STR("secret")) == RK_STATUS_FAILED);
    rk_credential_unref(credential);
    rk_credentials_unref(credentials);
    rk_app_free(app);
}

typedef void (*violation_fn)(void);

static void invalid_utf8(void) {
    const char bytes[] = {(char)0xff, (char)0xfe};
    rk_str text = {bytes, sizeof bytes};
    rk_text_document_unref(rk_text_document_new(text));
}

static void null_handle(void) {
    rk_text_document_length(NULL);
}

static void unknown_enum(void) {
    rk_file_chooser_free(rk_file_chooser_new((rk_file_chooser_purpose)99, RK_STR("Open")));
}

static void short_pixels(void) {
    const uint8_t pixels[4] = {0};
    rk_image_unref(rk_image_new_rgba(2, 2, pixels, sizeof pixels));
}

static void bad_application_id(void) {
    rk_app_free(rk_app_new(RK_STR("not an id")));
}

static void filter_pattern_without_filter(void) {
    rk_file_chooser *chooser = rk_file_chooser_new(RK_FILE_CHOOSER_PURPOSE_SAVE, RK_STR("Save"));
    rk_file_chooser_add_filter_pattern(chooser, RK_STR("*.txt"));
}

static void *read_length(void *document) {
    rk_text_document_length(document);
    return NULL;
}

static void document_on_another_thread(void) {
    rk_text_document *document = rk_text_document_new(RK_STR("local"));
    pthread_t thread;
    pthread_create(&thread, NULL, read_length, document);
    pthread_join(thread, NULL);
}

static void loud_volume(void) {
    rk_sound_set_volume(rk_sound_new(RK_STR("/nonexistent.ogg")), 2);
}

static void negative_seek(void) {
    rk_video_seek(rk_video_new(RK_STR("/nonexistent.webm")), -1);
}

static void absent_cover(void) {
    rk_image_unref(rk_sound_tags_cover(rk_sound_tags_new(RK_STR("/nonexistent.flac"), 64)));
}

static void unknown_setting(void) {
    rk_settings_get_int(rk_app_settings(rk_app_new(RK_STR("org.rikka.sdk.test"))), RK_STR("nope"));
}

static void setting_of_another_type(void) {
    rk_settings_get_bool(rk_app_settings(rk_app_new_manifest(rk_cstr(SETTINGS_MANIFEST))),
                         RK_STR("font_size"));
}

static void invalid_manifest(void) {
    rk_app_free(rk_app_new_manifest(RK_STR("id = 3")));
}

static void reversed_fraction_digits(void) {
    rk_string_free(rk_format_number(1, 3, 2));
}

static void unknown_currency(void) {
    rk_string_free(rk_format_currency(1, RK_STR("EURO")));
}

struct violation {
    const char *name;
    violation_fn run;
    const char *diagnostic;
};

static const struct violation VIOLATIONS[] = {
    {"invalid UTF-8", invalid_utf8, "rikka: rk_text_document_new: `text` is not UTF-8"},
    {"NULL handle", null_handle, "rikka: rk_text_document_length: `document` is NULL"},
    {"unknown enum", unknown_enum, "rikka: rk_file_chooser_new: `purpose` is not a valid rk_file_chooser_purpose: 99"},
    {"short pixels", short_pixels, "rikka: rk_image_new_rgba: 4 bytes are not 2 x 2 RGBA8 pixels"},
    {"bad application id", bad_application_id, "rikka: rk_app_new: `not an id` is not a reverse-DNS application id"},
    {"pattern without filter", filter_pattern_without_filter, "rikka: rk_file_chooser_add_filter_pattern: no filter was added"},
    {"another thread", document_on_another_thread, "rikka: rk_text_document_length: `document` belongs to another thread"},
    {"loud volume", loud_volume, "rikka: rk_sound_set_volume: the volume 2 is not between 0 and 1"},
    {"negative seek", negative_seek, "rikka: rk_video_seek: the position -1 is not a finite number of seconds of at least 0"},
    {"absent cover", absent_cover, "rikka: rk_sound_tags_cover: the sound has no cover; check has_cover first"},
    {"unknown setting", unknown_setting, "rikka: rk_settings_get_int: `nope` is not a setting of org.rikka.sdk.test"},
    {"setting of another type", setting_of_another_type, "rikka: rk_settings_get_bool: `font_size` holds Int, not Bool"},
    {"invalid manifest", invalid_manifest, "rikka: rk_app_new_manifest: invalid manifest"},
    {"reversed fraction digits", reversed_fraction_digits,
     "rikka: rk_format_number: 3 to 2 fraction digits is not a range within 0 to 20"},
    {"unknown currency", unknown_currency, "rikka: rk_format_currency: invalid currency code `EURO`"},
};

static void contract_violations_abort_with_a_diagnostic(void) {
    for (size_t index = 0; index < sizeof VIOLATIONS / sizeof VIOLATIONS[0]; index++) {
        const struct violation *violation = &VIOLATIONS[index];
        int pipe_ends[2];
        CHECK(pipe(pipe_ends) == 0);
        fflush(stderr);
        pid_t child = fork();
        if (child == 0) {
            struct rlimit no_core = {0, 0};
            setrlimit(RLIMIT_CORE, &no_core);
            dup2(pipe_ends[1], STDERR_FILENO);
            close(pipe_ends[0]);
            violation->run();
            _exit(0);
        }
        close(pipe_ends[1]);
        char printed[1024] = {0};
        size_t length = 0;
        ssize_t read_now;
        while (length < sizeof printed - 1 &&
               (read_now = read(pipe_ends[0], printed + length, sizeof printed - 1 - length)) > 0) {
            length += (size_t)read_now;
        }
        close(pipe_ends[0]);
        int status = 0;
        waitpid(child, &status, 0);
        bool aborted = WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT;
        bool named = strstr(printed, violation->diagnostic) != NULL;
        if (!aborted || !named) {
            fprintf(stderr, "%s: aborted %d, printed: %s\n", violation->name, aborted, printed);
        }
        CHECK(aborted);
        CHECK(named);
    }
}

int main(void) {
    version_matches_header();
    text_round_trips_utf8();
    document_tracks_edits_and_undo();
    document_insert_replaces_selection();
    releasing_null_does_nothing();
    builders_release_their_closures();
    images_copy_their_input();
    missing_media_fails_at_once();
    sound_tags_read_titles_artists_and_covers();
    opening_rejects_what_cannot_be_opened();
    settings_keep_values_within_their_range();
    messages_translate_in_the_chosen_language();
    numbers_and_lists_follow_the_language();
    credentials_without_a_keyring_say_why();
    contract_violations_abort_with_a_diagnostic();
    running_without_a_display_fails_cleanly();
    if (failures > 0) {
        fprintf(stderr, "%d checks failed\n", failures);
        return 1;
    }
    return 0;
}
