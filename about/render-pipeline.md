## Render Pass

## Vertex/Instance Shader/Buffer

## Fragment Shader

## Bind Groups -> Global Variables 

One bind group is an array of global variables available in the shader. 

### Layout

Each bind group starts by making a layout by calling create_bind_group_layout. You give it an array of BindGroupLayoutEntry 
each of which becomes one global variable in the shader. Each entry has a binding index, unique in this bind group, 
which is the index in @binding in the shader. The visibility field tells it which parts of the shader 
(vertex, fragment, compute or a combination) can see it. So different entries of a single bind group may be seen by 
different types of shader (but referenced by different indexes anyway). 

The entry also has a type: 

- texture: a big array (generally 2d) you can sample from in the shader. becomes a texture_2d typed shader variable. 
           you also tell it the type of data it can sample out (float, uint, depth). 
- sampler: a strategy for sampling from a texture. you tell it compare or yes/no filtering which has to match the texture you use it on
- buffer: just some random data. you tell it uniform or storage (which the shader maybe can write to). count can just be None.
          it can just be a struct, but you don't have to manually specify the sizes of all the fields like a vertex buffer layout would need. 

When you call create_render_pipeline you need to pass it a layout for all your bind groups together which comes from 
create_pipeline_layout which you give a bind_group_layouts array. The indexes of layouts in that array will be used 
again in set_bind_group and then are used in the shader in @group. So when you want to declare a global variable from the shader, 
you tell it the index of the bind group and then the index of the binding within that group. 

So now the render pipeline knows the shape of all the globals it wants but has no data for them. 

### Resource

A BindingResource is just a pointer to some byte array. 

**Texture**

Load an image file and decode it into rgba8 as a big byte array. Then you call create_texture and tell it 
the size, dimension of your sampling coordinates, format of the image data, and usage, which needs to 
match how cpu and gpu will read/write and what you said in the layout. Now that Texture is like the memory address of a big array. 
So you can call write_texture, being careful to tell it the correct size, to copy your array of image data into 
that special array that lives near the gpu. Then create_view on that texture gives you a fancy pointer with extra metadata 
that can be wrapped in a BindingResource.

**Sampler**

The descriptor for create_sampler doesn't actually depend on the individual texture but the aspect/dimension/mip level/etc settings
probably have to match the texture it will be used on, so maybe you might as well give each texture its own sampler. 

**Buffer**

Exactly like the vertex buffer, you create_buffer_init with the raw bytes of your struct. Just have usage UNIFORM/STORAGE instead of VERTEX/INDEX. 
Calling as_entire_binding on that buffer object gives you a BindingResource. 

### Bind Group

A bind group has two parts: an array of (binding index, resource) pairs, and a bind group layout that knows the types of those resources. 
So the same layout can be used for many bind groups that are the same shape (types) but have different data in the resources.
create_bind_group gives you one you can reuse as long as you want that combination of pointers. 
When you want to update the data in a buffer, you don't have to recreate the bind group, you can call write_buffer again and 
since the BindingResource is a pointer it will have the new data next time you set_bind_group on the render_pass. 

Before every draw call you call set_bind_group to link each group index to a bind group that has the layout the pipeline expects 
for that index. So each draw call gets different resource pointers for the global variables in the shaders. 
For example, the pipeline knows that the shaders always need pointers to a texture, a sampler, and a camera transform, but you 
can swap out the texture before drawing each mesh.
