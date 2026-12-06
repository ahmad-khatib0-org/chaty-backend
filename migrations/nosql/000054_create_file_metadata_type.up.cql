CREATE TYPE IF NOT EXISTS file_metadata_file (
    file_type text
);

CREATE TYPE IF NOT EXISTS file_metadata_text (
    text_length bigint
);

CREATE TYPE IF NOT EXISTS file_metadata_image (
    width bigint,
    height bigint
);

CREATE TYPE IF NOT EXISTS file_metadata_video (
    width bigint,
    height bigint
);

CREATE TYPE IF NOT EXISTS file_metadata_audio (
    audio_duration bigint
);

CREATE TYPE IF NOT EXISTS file_metadata (
    file frozen<file_metadata_file>,
    text frozen<file_metadata_text>,
    image frozen<file_metadata_image>,
    video frozen<file_metadata_video>,
    audio frozen<file_metadata_audio>
);

ALTER TYPE file_type ADD metadata frozen<file_metadata>;
