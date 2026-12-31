
addr_null_compare_past_a_subobject_size_query.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x1, sp, #0x8
               	mov	x0, #0x0                // =0
               	strb	w0, [x1, x0]
               	add	x2, x0, #0x1
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x2
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x18
               	b.lo	<addr>
               	ldr	x0, [sp, #0x10]
               	mov	x17, #0x908             // =2312
               	movk	x17, #0xb0a, lsl #16
               	movk	x17, #0xd0c, lsl #32
               	movk	x17, #0xf0e, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x2               // =2
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
