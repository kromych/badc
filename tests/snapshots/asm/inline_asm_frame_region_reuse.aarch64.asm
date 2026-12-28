
inline_asm_frame_region_reuse.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	cmp	x1, #0x8
               	mov	x17, #0x1               // =1
               	csel	x0, x0, x17, eq
               	ret
