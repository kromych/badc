
runtime_array_member.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x2, x1, #0x1
               	ldrsw	x1, [sp, #0x8]
               	add	x3, x1, #0x2
               	ldrsw	x1, [sp, #0x8]
               	add	x4, x1, #0x3
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x64
               	cmp	w0, #0xa
               	b.ne	<addr>
               	cmp	w2, #0xb
               	b.ne	<addr>
               	cmp	w3, #0xc
               	b.ne	<addr>
               	cmp	w4, #0xd
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w1, #0x6e
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x1
               	ldrsw	x2, [sp, #0x8]
               	cmp	w0, #0xa
               	b.ne	<addr>
               	cmp	w1, #0xb
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w2, #0xa
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x2
               	ldrsw	x2, [sp, #0x8]
               	add	x2, x2, #0x4
               	cmp	w0, #0xa
               	b.ne	<addr>
               	cmp	w1, #0xc
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w2, #0xe
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x1
               	cmp	w0, #0xa
               	b.ne	<addr>
               	cmp	w1, #0xb
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	add	x1, x1, #0x1
               	ldrsw	x2, [sp, #0x8]
               	add	x2, x2, #0x2
               	ldrsw	x3, [sp, #0x8]
               	add	x3, x3, #0x3
               	ldrsw	x4, [sp, #0x8]
               	add	x4, x4, #0x4
               	ldrsw	x5, [sp, #0x8]
               	add	x5, x5, #0x5
               	ldrsw	x6, [sp, #0x8]
               	add	x6, x6, #0x6
               	cmp	w0, #0xa
               	b.ne	<addr>
               	cmp	w1, #0xb
               	b.ne	<addr>
               	cmp	w2, #0xc
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w3, #0xd
               	b.ne	<addr>
               	cmp	w4, #0xe
               	b.ne	<addr>
               	cmp	w5, #0xf
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w6, #0x10
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	add	x0, x0, #0x1
               	ldrsw	x1, [sp, #0x8]
               	ldrsw	x2, [sp, #0x8]
               	add	x2, x2, #0x2
               	cmp	w1, #0xa
               	b.ne	<addr>
               	cmp	w2, #0xc
               	b.ne	<addr>
               	cmp	w0, #0xb
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
