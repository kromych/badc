
bitfield_runtime_init.aarch64:	file format elf64-littleaarch64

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

<build_packed>:
               	and	x0, x0, #0xf
               	and	x3, x1, #0xf
               	orr	x1, x0, x3, lsl #4
               	and	x4, x2, #0x1f
               	orr	x1, x1, x4, lsl #8
               	and	x4, x1, #0xf
               	cmp	w4, w0
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	ubfx	x4, x1, #4, #4
               	cmp	w4, w3
               	cset	x3, eq
               	cbz	x3, <addr>
               	sbfx	x1, x1, #8, #5
               	cmp	w1, w2
               	cset	x1, eq
               	cmp	x1, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, x0, ne
               	ret
               	mov	x1, x0
               	b	<addr>
               	mov	x3, x0
               	b	<addr>

<build_mixed>:
               	and	x0, x0, #0xffff
               	and	x3, x1, #0x7
               	orr	x1, x0, x3, lsl #16
               	and	x4, x2, #0x3ff
               	orr	x1, x1, x4, lsl #19
               	and	x2, x1, #0xffff
               	cmp	w2, w0
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	ubfx	x2, x1, #16, #3
               	cmp	w2, w3
               	cset	x2, eq
               	cbz	x2, <addr>
               	eor	x1, x4, x1, asr #19
               	cmp	w1, #0x0
               	cset	x1, eq
               	cmp	x1, #0x0
               	mov	x16, #0x1               // =1
               	csel	x1, x16, x0, ne
               	cmp	x1, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, x0, ne
               	ret
               	mov	x1, x0
               	b	<addr>
               	mov	x2, x0
               	b	<addr>

<main>:
               	mov	x0, #0x0                // =0
               	ret
