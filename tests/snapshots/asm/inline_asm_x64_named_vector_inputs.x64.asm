
inline_asm_x64_named_vector_inputs.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<from_arguments>:
               	movapd	%xmm0, %xmm3
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm3
               	movapd	%xmm3, %xmm0
               	retq

<in_turns>:
               	movapd	%xmm0, %xmm5
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm5
               	vpcmpeqd	%xmm4, %xmm4, %xmm4
               	vpxor	%xmm4, %xmm2, %xmm0
               	pblendvb	%xmm0, %xmm5, %xmm1
               	movapd	%xmm1, %xmm3
               	paddb	%xmm3, %xmm2
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm5
               	vpxor	%xmm4, %xmm2, %xmm0
               	pblendvb	%xmm0, %xmm5, %xmm1
               	movapd	%xmm1, %xmm3
               	paddb	%xmm3, %xmm2
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm5
               	vpxor	%xmm4, %xmm2, %xmm0
               	pblendvb	%xmm0, %xmm5, %xmm1
               	movapd	%xmm1, %xmm3
               	paddb	%xmm3, %xmm2
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm5
               	vpxor	%xmm4, %xmm2, %xmm0
               	pblendvb	%xmm0, %xmm5, %xmm1
               	movapd	%xmm1, %xmm3
               	paddb	%xmm3, %xmm2
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm5
               	vpxor	%xmm4, %xmm2, %xmm0
               	pblendvb	%xmm0, %xmm5, %xmm1
               	movapd	%xmm1, %xmm3
               	movapd	%xmm2, %xmm0
               	paddb	%xmm3, %xmm0
               	vpaddb	%xmm1, %xmm5, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm0
               	retq

<of_one_value>:
               	movapd	%xmm0, %xmm2
               	movapd	%xmm1, %xmm0
               	movapd	%xmm2, %xmm3
               	pblendvb	%xmm0, %xmm1, %xmm3
               	movapd	%xmm1, %xmm0
               	pblendvb	%xmm0, %xmm2, %xmm2
               	vpaddb	%xmm2, %xmm3, %xmm0
               	retq

<crowded>:
               	subq	$0x128, %rsp            # imm = 0x128
               	xorl	%eax, %eax
               	leaq	(%rsp), %rdx
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rdx
               	addq	%rdi, %rcx
               	incq	%rax
               	movq	%rax, %rsi
               	shlq	$0x4, %rsi
               	addq	%rdi, %rsi
               	movups	(%rcx), %xmm0
               	vpaddb	(%rsi), %xmm0, %xmm0
               	movups	%xmm0, (%rdx)
               	cmpl	$0x12, %eax
               	jl	<addr>
               	leaq	(%rsp), %rdx
               	movups	0x30(%rsp), %xmm1
               	movups	0x110(%rsp), %xmm2
               	movups	0x90(%rsp), %xmm0
               	movapd	%xmm1, %xmm3
               	pblendvb	%xmm0, %xmm2, %xmm3
               	movups	0x100(%rsp), %xmm0
               	movaps	%xmm0, %xmm2
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x0, %ecx, %xmm1, %xmm1
               	vpextrb	$0x1, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x1, %ecx, %xmm1, %xmm1
               	vpextrb	$0x2, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x2, %ecx, %xmm1, %xmm1
               	vpextrb	$0x3, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x3, %ecx, %xmm1, %xmm1
               	vpextrb	$0x4, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x4, %ecx, %xmm1, %xmm1
               	vpextrb	$0x5, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x5, %ecx, %xmm1, %xmm1
               	vpextrb	$0x6, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x6, %ecx, %xmm1, %xmm1
               	vpextrb	$0x7, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x7, %ecx, %xmm1, %xmm1
               	vpextrb	$0x8, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x8, %ecx, %xmm1, %xmm1
               	vpextrb	$0x9, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x9, %ecx, %xmm1, %xmm1
               	vpextrb	$0xa, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xa, %ecx, %xmm1, %xmm1
               	vpextrb	$0xb, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xb, %ecx, %xmm1, %xmm1
               	vpextrb	$0xc, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xc, %ecx, %xmm1, %xmm1
               	vpextrb	$0xd, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xd, %ecx, %xmm1, %xmm1
               	vpextrb	$0xe, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xe, %ecx, %xmm1, %xmm1
               	vpextrb	$0xf, %xmm0, %ecx
               	shll	%ecx
               	movapd	%xmm1, %xmm0
               	vpinsrb	$0xf, %ecx, %xmm0, %xmm0
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rdx, %rcx
               	vpxor	(%rcx), %xmm0, %xmm0
               	incq	%rax
               	cmpl	$0x12, %eax
               	jl	<addr>
               	vpaddb	%xmm3, %xmm0, %xmm0
               	vpaddb	%xmm2, %xmm0, %xmm0
               	addq	$0x128, %rsp            # imm = 0x128
               	retq

<main>:
               	subq	$0x2d8, %rsp            # imm = 0x2D8
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	leaq	(%rsp), %rax
               	movq	%rcx, %rsi
               	shlq	$0x4, %rsi
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rdi
               	shrq	$0x10, %rdi
               	movb	%dil, (%rsp,%rsi)
               	addq	%rsi, %rax
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x1(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x2(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x3(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x4(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x5(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x6(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x7(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x8(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0x9(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xa(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xb(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xc(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xd(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xe(%rax)
               	imull	$0x41c64e6d, %edx, %edx # imm = 0x41C64E6D
               	addl	$0x3039, %edx           # imm = 0x3039
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	movb	%sil, 0xf(%rax)
               	incq	%rcx
               	cmpl	$0x13, %ecx
               	jl	<addr>
               	movups	(%rsp), %xmm3
               	movups	0x10(%rsp), %xmm4
               	movups	0x20(%rsp), %xmm6
               	movups	%xmm3, 0x2c0(%rsp)
               	movups	%xmm4, 0x2b0(%rsp)
               	movups	%xmm6, 0x2a0(%rsp)
               	movapd	%xmm3, %xmm0
               	movapd	%xmm6, %xmm2
               	movapd	%xmm4, %xmm1
               	callq	<addr>
               	movups	0x2c0(%rsp), %xmm3
               	movups	0x2b0(%rsp), %xmm4
               	movups	0x2a0(%rsp), %xmm6
               	movups	%xmm3, 0x250(%rsp)
               	movups	%xmm4, 0x260(%rsp)
               	movups	%xmm6, 0x130(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x130(%rsp,%rax)
               	je	<addr>
               	movzbq	0x260(%rsp,%rax), %rcx
               	movb	%cl, 0x250(%rsp,%rax)
               	jmp	<addr>
               	movups	0x250(%rsp), %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x2d8, %rsp            # imm = 0x2D8
               	retq
               	movups	%xmm3, 0x2c0(%rsp)
               	movups	%xmm4, 0x2b0(%rsp)
               	movups	%xmm6, 0x2a0(%rsp)
               	movapd	%xmm3, %xmm0
               	movapd	%xmm4, %xmm1
               	callq	<addr>
               	movups	0x2c0(%rsp), %xmm3
               	movups	0x2b0(%rsp), %xmm4
               	movups	0x2a0(%rsp), %xmm6
               	movups	%xmm3, 0x250(%rsp)
               	movups	%xmm4, 0x260(%rsp)
               	movups	%xmm4, 0x130(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x130(%rsp,%rax)
               	je	<addr>
               	movzbq	0x260(%rsp,%rax), %rcx
               	movb	%cl, 0x250(%rsp,%rax)
               	jmp	<addr>
               	movups	0x250(%rsp), %xmm1
               	vpaddb	%xmm3, %xmm1, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x2d8, %rsp            # imm = 0x2D8
               	retq
               	xorl	%r8d, %r8d
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	movapd	%xmm6, %xmm1
               	movapd	%xmm3, %xmm5
               	movapd	%xmm4, %xmm2
               	movups	%xmm5, 0x270(%rsp)
               	movups	%xmm2, 0x280(%rsp)
               	movups	%xmm1, 0x290(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	nopw	(%rax,%rax)
               	testb	$-0x80, 0x290(%rsp,%rax)
               	je	<addr>
               	movzbq	0x280(%rsp,%rax), %rcx
               	movb	%cl, 0x270(%rsp,%rax)
               	jmp	<addr>
               	movups	0x270(%rsp), %xmm5
               	vpxor	%xmm0, %xmm1, %xmm7
               	movups	%xmm2, 0x250(%rsp)
               	movups	%xmm5, 0x260(%rsp)
               	movups	%xmm7, 0x130(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x130(%rsp,%rax)
               	je	<addr>
               	movzbq	0x260(%rsp,%rax), %rcx
               	movb	%cl, 0x250(%rsp,%rax)
               	jmp	<addr>
               	movups	0x250(%rsp), %xmm2
               	vpaddb	%xmm2, %xmm1, %xmm1
               	incl	%r8d
               	nopw	(%rax,%rax)
               	cmpl	$0x5, %r8d
               	jl	<addr>
               	movups	%xmm1, 0x2c0(%rsp)
               	movups	%xmm2, 0x2b0(%rsp)
               	movups	%xmm5, 0x2a0(%rsp)
               	movapd	%xmm3, %xmm0
               	movapd	%xmm6, %xmm2
               	movapd	%xmm4, %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	movups	0x2c0(%rsp), %xmm1
               	movups	0x2b0(%rsp), %xmm2
               	movups	0x2a0(%rsp), %xmm5
               	vpaddb	%xmm2, %xmm5, %xmm2
               	vpaddb	%xmm1, %xmm2, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x2d8, %rsp            # imm = 0x2D8
               	retq
               	xorl	%eax, %eax
               	xorps	%xmm1, %xmm1
               	leaq	%cs:0x130(%rsp), %rdx
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	leaq	(%rdx,%rcx), %rsi
               	leaq	(%rsp), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	addq	%rdi, %rdx
               	movups	(%rcx), %xmm0
               	vpaddb	(%rdx), %xmm0, %xmm0
               	movups	%xmm0, (%rsi)
               	vpextrb	$0x0, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x0, %ecx, %xmm2, %xmm2
               	vpextrb	$0x1, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x1, %ecx, %xmm2, %xmm2
               	vpextrb	$0x2, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x2, %ecx, %xmm2, %xmm2
               	vpextrb	$0x3, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x3, %ecx, %xmm2, %xmm2
               	vpextrb	$0x4, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x4, %ecx, %xmm2, %xmm2
               	vpextrb	$0x5, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x5, %ecx, %xmm2, %xmm2
               	vpextrb	$0x6, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x6, %ecx, %xmm2, %xmm2
               	vpextrb	$0x7, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x7, %ecx, %xmm2, %xmm2
               	vpextrb	$0x8, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x8, %ecx, %xmm2, %xmm2
               	vpextrb	$0x9, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0x9, %ecx, %xmm2, %xmm2
               	vpextrb	$0xa, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0xa, %ecx, %xmm2, %xmm2
               	vpextrb	$0xb, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0xb, %ecx, %xmm2, %xmm2
               	vpextrb	$0xc, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0xc, %ecx, %xmm2, %xmm2
               	vpextrb	$0xd, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0xd, %ecx, %xmm2, %xmm2
               	vpextrb	$0xe, %xmm1, %ecx
               	shll	%ecx
               	vpinsrb	$0xe, %ecx, %xmm2, %xmm2
               	vpextrb	$0xf, %xmm1, %ecx
               	shll	%ecx
               	movapd	%xmm2, %xmm1
               	vpinsrb	$0xf, %ecx, %xmm1, %xmm1
               	vpxor	%xmm0, %xmm1, %xmm1
               	cmpl	$0x12, %eax
               	jl	<addr>
               	movups	%xmm1, 0x2c0(%rsp)
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	movups	0x2c0(%rsp), %xmm1
               	leaq	0x130(%rsp), %rax
               	leaq	0x30(%rax), %rcx
               	leaq	0x110(%rax), %rdx
               	addq	$0x90, %rax
               	leaq	0x290(%rsp), %rsi
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rsi)
               	leaq	0x250(%rsp), %rdi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rdi)
               	leaq	0x260(%rsp), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	nopw	(%rax,%rax)
               	testb	$-0x80, 0x260(%rsp,%rax)
               	je	<addr>
               	movzbq	0x250(%rsp,%rax), %rcx
               	movb	%cl, 0x290(%rsp,%rax)
               	jmp	<addr>
               	movups	0x290(%rsp), %xmm2
               	vpaddb	%xmm2, %xmm1, %xmm1
               	movups	0x230(%rsp), %xmm2
               	vpaddb	%xmm2, %xmm1, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x2d8, %rsp            # imm = 0x2D8
               	retq
               	movl	$0x2a, %eax
               	addq	$0x2d8, %rsp            # imm = 0x2D8
               	retq
