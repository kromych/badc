
alloca_call_args.aarch64:	file format elf64-littleaarch64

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

<sum10>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x6
               	add	x0, x0, x7
               	ldr	x1, [x29, #0x10]
               	add	x0, x0, x1
               	ldr	x1, [x29, #0x18]
               	add	x0, x0, x1
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x100000           // =1048576
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x1, sp
               	sub	x1, x1, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7                // =7
               	strb	w2, [x1, x0]
               	add	x3, x0, #0x1, lsl #12   // =0x1000
               	strb	w2, [x1, x3]
               	add	x3, x0, #0x2, lsl #12   // =0x2000
               	strb	w2, [x1, x3]
               	add	x3, x0, #0x3, lsl #12   // =0x3000
               	strb	w2, [x1, x3]
               	add	x0, x0, #0x4, lsl #12   // =0x4000
               	cmp	w0, #0x100, lsl #12     // =0x100000
               	b.lt	<addr>
               	mov	x17, #0xfffff           // =1048575
               	add	x0, x1, x17
               	mov	x7, #0x8                // =8
               	strb	w7, [x0]
               	ldrb	w0, [x1]
               	add	x20, x0, #0x8
               	adrp	x0, <page>
               	ldr	x9, [x0, #0x10]
               	sub	sp, sp, #0x10
               	mov	x16, #0x9               // =9
               	str	x16, [sp]
               	mov	x16, #0xa               // =10
               	str	x16, [sp, #0x8]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	mov	x2, #0x3                // =3
               	mov	x3, #0x4                // =4
               	mov	x4, #0x5                // =5
               	mov	x5, #0x6                // =6
               	mov	x6, #0x7                // =7
               	blr	x9
               	add	sp, sp, #0x10
               	cmp	w20, #0xf
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	sub	sp, x29, #0x20
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	cmp	x0, #0x37
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	sub	sp, x29, #0x20
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x0, #0x2a               // =42
               	sub	sp, x29, #0x20
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
