/* BlueGlass extension, compiled inside the pinned SDL 2.32.8 GXM driver.
 * No private struct offsets are guessed; all types are from that SDL source.
 * Frame allocations belong to AvPlayer. Never upload/convert them on the CPU. */
int bg_vita_gxm_ready(SDL_Renderer *renderer)
{
    return renderer && renderer->RunCommandQueue == VITA_GXM_RunCommandQueue;
}
int bg_vita_gxm_draw(SDL_Renderer *renderer, SDL_Texture *texture,
                     const void *frame, unsigned width, unsigned height)
{
    if (!bg_vita_gxm_ready(renderer) || !texture || texture->renderer != renderer
        || !frame || ((uintptr_t)frame & 63) || width != 960
        || (height != 540 && height != 544) || texture->w != (int)width
        || texture->h != (int)height || texture->native || !texture->driverdata
        || texture->format != SDL_PIXELFORMAT_ABGR8888) return -1;
    if (SDL_RenderFlush(renderer) < 0) return -1;
    VITA_GXM_RenderData *data = renderer->driverdata;
    VITA_GXM_TextureData *native = texture->driverdata;
    if (!native->tex) return -1;
    SceGxmTexture descriptor;
    int rc = sceGxmTextureInitLinear(&descriptor, frame,
        SCE_GXM_TEXTURE_FORMAT_YVU420P2_CSC1, width, height, 0);
    if (rc < 0 || sceGxmTextureValidate(&descriptor) < 0) return -1;
    sceGxmTextureSetMinFilter(&descriptor, SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetMagFilter(&descriptor, SCE_GXM_TEXTURE_FILTER_LINEAR);
    if (sceGxmSetYuvProfile(data->gxm_context, 1, SCE_GXM_YUV_PROFILE_BT709_STANDARD) < 0)
        return -1;
    /* Swap ONLY the descriptor, not SDL's allocation ownership. Restore it even
     * on submission failure, and finish sampling before AvPlayer can recycle. */
    SceGxmTexture owned = native->tex->gxm_tex;
    native->tex->gxm_tex = descriptor;
    const SDL_Rect source = {0, 0, 960, 540};
    const SDL_Rect target = {0, 0, 960, 544};
    rc = SDL_RenderCopy(renderer, texture, &source, &target);
    int flushed = SDL_RenderFlush(renderer);
    sceGxmFinish(data->gxm_context);
    native->tex->gxm_tex = owned;
    return rc < 0 ? rc : flushed;
}

void bg_vita_gxm_finish(SDL_Renderer *renderer)
{
    if (!bg_vita_gxm_ready(renderer)) return;
    SDL_RenderFlush(renderer);
    VITA_GXM_RenderData *data = renderer->driverdata;
    sceGxmFinish(data->gxm_context);
}
