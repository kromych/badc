
rotate_variable_count.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x6, #0x0                // =0
               	mov	x7, sp
               	mov	x2, #0x1                // =1
               	str	w2, [sp, #0x30]
               	b	<addr>
               	ldr	x3, [x7, x6, lsl #3]
               	ldrsw	x0, [sp, #0x30]
               	ror	x8, x3, x0
               	ldrsw	x5, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	lsl	x4, x2, x0
               	and	x4, x3, x4
               	cbz	x4, <addr>
               	sub	x4, x0, x5
               	and	x4, x4, #0x3f
               	lsl	x4, x2, x4
               	orr	x1, x1, x4
               	b	<addr>
               	cmp	x8, x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x30]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x30]
               	ldrsw	x0, [sp, #0x30]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	add	x6, x6, #0x1
               	cmp	w6, #0x6
               	b.lo	<addr>
               	mov	x3, #0xcdef             // =52719
               	movk	x3, #0x89ab, lsl #16
               	movk	x3, #0x4567, lsl #32
               	movk	x3, #0x123, lsl #48
               	str	x3, [sp, #0x38]
               	ldr	x0, [sp, #0x38]
               	lsr	x0, x0, #7
               	ldr	x1, [sp, #0x38]
               	orr	x5, x0, x1, lsl #57
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	mov	x2, #0x1                // =1
               	lsl	x4, x2, x0
               	and	x4, x3, x4
               	cbz	x4, <addr>
               	sub	x4, x0, #0x7
               	and	x4, x4, #0x3f
               	lsl	x2, x2, x4
               	orr	x1, x1, x2
               	b	<addr>
               	cmp	x5, x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
