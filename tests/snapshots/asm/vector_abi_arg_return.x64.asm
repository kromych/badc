
vector_abi_arg_return.x64:	file format elf64-x86-64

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

<vec_sub>:
               	vpsubb	%xmm0, %xmm1, %xmm0
               	retq

<vec8_sub>:
               	vpsubb	%xmm0, %xmm1, %xmm0
               	retq

<vecf_add>:
               	vaddps	%xmm1, %xmm0, %xmm0
               	retq

<wrap_double>:
               	vpaddb	%xmm0, %xmm0, %xmm0
               	retq

<nine>:
               	subq	$0x18, %rsp
               	movq	0x20(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x28(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	vpaddb	%xmm2, %xmm0, %xmm0
               	vpaddb	%xmm3, %xmm0, %xmm0
               	vpaddb	%xmm4, %xmm0, %xmm0
               	vpaddb	%xmm5, %xmm0, %xmm0
               	vpaddb	%xmm6, %xmm0, %xmm0
               	vpaddb	%xmm7, %xmm0, %xmm0
               	movups	(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x18, %rsp
               	retq

<mixed>:
               	vpextrb	$0x0, %xmm0, %eax
               	vpextrb	$0x0, %xmm2, %ecx
               	subl	%ecx, %eax
               	movslq	%eax, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	vfmadd231sd	%xmm3, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm3) + xmm0
               	retq

<wide_sub>:
               	vpsubb	%ymm0, %ymm1, %ymm0
               	retq

<ramp>:
               	andl	$0xff, %edi
               	vpinsrb	$0x0, %edi, %xmm0, %xmm0
               	leal	0x1(%rdi), %eax
               	vpinsrb	$0x1, %eax, %xmm0, %xmm0
               	leal	0x2(%rdi), %eax
               	vpinsrb	$0x2, %eax, %xmm0, %xmm0
               	leal	0x3(%rdi), %eax
               	vpinsrb	$0x3, %eax, %xmm0, %xmm0
               	leal	0x4(%rdi), %eax
               	vpinsrb	$0x4, %eax, %xmm0, %xmm0
               	leal	0x5(%rdi), %eax
               	vpinsrb	$0x5, %eax, %xmm0, %xmm0
               	leal	0x6(%rdi), %eax
               	vpinsrb	$0x6, %eax, %xmm0, %xmm0
               	leal	0x7(%rdi), %eax
               	vpinsrb	$0x7, %eax, %xmm0, %xmm0
               	leal	0x8(%rdi), %eax
               	vpinsrb	$0x8, %eax, %xmm0, %xmm0
               	leal	0x9(%rdi), %eax
               	vpinsrb	$0x9, %eax, %xmm0, %xmm0
               	leal	0xa(%rdi), %eax
               	vpinsrb	$0xa, %eax, %xmm0, %xmm0
               	leal	0xb(%rdi), %eax
               	vpinsrb	$0xb, %eax, %xmm0, %xmm0
               	leal	0xc(%rdi), %eax
               	vpinsrb	$0xc, %eax, %xmm0, %xmm0
               	leal	0xd(%rdi), %eax
               	vpinsrb	$0xd, %eax, %xmm0, %xmm0
               	leal	0xe(%rdi), %eax
               	vpinsrb	$0xe, %eax, %xmm0, %xmm0
               	leal	0xf(%rdi), %eax
               	vpinsrb	$0xf, %eax, %xmm0, %xmm0
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movl	$0x1, %edi
               	callq	<addr>
               	vmovups	%xmm0, -0x10(%rbp)
               	movl	$0x64, %edi
               	callq	<addr>
               	vmovups	-0x10(%rbp), %xmm15
               	vpsubb	%xmm15, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpl	$0x63, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	vmovq	<rip>, %xmm0
               	vmovq	<rip>, %xmm1
               	vpsubb	%xmm0, %xmm1, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpl	$0x27, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpl	$0x27, %eax
               	jne	<addr>
               	vmovdqu	<rip>, %xmm0
               	vaddps	<rip>, %xmm0, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	movl	$0x2, %edi
               	callq	<addr>
               	vpaddb	%xmm0, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpq	$0x4, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpq	$0x6, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpq	$0x8, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpq	$0xa, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpq	$0xc, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpq	$0xe, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpq	$0x10, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpq	$0x12, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	cmpq	$0x14, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	cmpq	$0x16, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	cmpq	$0x18, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	cmpq	$0x1a, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	cmpq	$0x1c, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	cmpq	$0x1e, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	cmpq	$0x20, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	cmpq	$0x22, %rax
               	jne	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	vpaddb	%xmm0, %xmm0, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm1
               	vpaddb	%xmm0, %xmm1, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpq	$0x9, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpq	$0x12, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpq	$0x1b, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpq	$0x24, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpq	$0x2d, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpq	$0x36, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpq	$0x3f, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpq	$0x48, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	cmpq	$0x51, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	cmpq	$0x5a, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	cmpq	$0x63, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	cmpq	$0x6c, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	cmpq	$0x75, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	cmpq	$0x7e, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	cmpq	$0x87, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	cmpq	$0x90, %rax
               	jne	<addr>
               	movl	$0x32, %edi
               	callq	<addr>
               	vmovups	%xmm0, -0x10(%rbp)
               	movl	$0xa, %edi
               	callq	<addr>
               	vmovups	-0x10(%rbp), %xmm14
               	vpextrb	$0x0, %xmm14, %eax
               	vpextrb	$0x0, %xmm0, %ecx
               	subl	%ecx, %eax
               	movslq	%eax, %rax
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rax, %xmm0, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	leaq	(%rsp), %rcx
               	leaq	0x20(%rsp), %rdx
               	xorl	%eax, %eax
               	vmovdqu	<rip>, %xmm0
               	vpaddb	<rip>, %xmm0, %xmm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%xmm1, (%rsi)
               	vpaddb	<rip>, %xmm0, %xmm1
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%xmm1, (%rsi)
               	vpaddb	<rip>, %xmm0, %xmm0
               	addq	$0x10, %rax
               	cmpq	$0x20, %rax
               	jne	<addr>
               	vmovups	0x20(%rsp), %ymm0
               	vmovups	(%rsp), %ymm1
               	vpsubb	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	xorl	%eax, %eax
               	vzeroupper
               	cmpb	$0x45, 0x20(%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x7, %eax
               	leave
               	retq
