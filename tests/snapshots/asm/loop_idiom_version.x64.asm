
loop_idiom_version.x64:	file format elf64-x86-64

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

<blocked3>:
               	subq	$0x28, %rsp
               	cmpl	$0x2, %edx
               	jbe	<addr>
               	movq	%rdi, %rcx
               	subq	%rsi, %rcx
               	movl	%edx, %eax
               	movl	$0xaaaaaaab, %r11d      # imm = 0xAAAAAAAB
               	imulq	%r11, %rax
               	shrq	$0x21, %rax
               	leaq	(%rax,%rax,2), %rax
               	cmpq	%rax, %rcx
               	jb	<addr>
               	movq	%rdi, 0x18(%rsp)
               	movq	%rsi, 0x10(%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movq	%rax, %rdx
               	callq	<addr>
               	movq	0x18(%rsp), %rdi
               	movq	0x10(%rsp), %rsi
               	movq	0x8(%rsp), %rdx
               	movl	%edx, %edx
               	movl	$0xaaaaaaab, %eax       # imm = 0xAAAAAAAB
               	imulq	%rdx, %rax
               	shrq	$0x21, %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	%rax, %rdi
               	addq	%rax, %rsi
               	subq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	-0x40(%rdx), %rcx
               	cmpq	$0x7fffffbf, %rcx       # imm = 0x7FFFFFBF
               	ja	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x40, %rcx
               	leaq	(%rdi,%rcx), %r8
               	leaq	(%rsi,%rcx), %r9
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	andl	$0x3f, %edx
               	movq	%rcx, %rax
               	leaq	(%rdi,%rax), %rcx
               	leaq	(%rsi,%rax), %r8
               	testl	%edx, %edx
               	je	<addr>
               	movzbq	(%r8), %r8
               	movb	%r8b, (%rcx)
               	decl	%edx
               	incq	%rax
               	leaq	(%rdi,%rax), %rcx
               	leaq	(%rsi,%rax), %r8
               	testl	%edx, %edx
               	jne	<addr>
               	addq	$0x28, %rsp
               	retq
               	movzbq	(%rsi), %rax
               	movb	%al, (%rdi)
               	movzbq	0x1(%rsi), %rax
               	movb	%al, 0x1(%rdi)
               	movzbq	0x2(%rsi), %rax
               	movb	%al, 0x2(%rdi)
               	addq	$0x3, %rdi
               	addq	$0x3, %rsi
               	subq	$0x3, %rdx
               	cmpl	$0x2, %edx
               	ja	<addr>
               	jmp	<addr>

<main>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	%r10, %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x30(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %rbp
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %r14
               	movq	0x30(%rsp), %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %r15
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %r12
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %r13
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	addq	0x38(%rsp), %rdi
               	movq	%rax, %rsi
               	addq	0x30(%rsp), %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	movl	$0x0, 0x60(%rsp)
               	jmp	<addr>
               	movslq	0x60(%rsp), %rax
               	movslq	0x60(%rsp), %rcx
               	movzbq	(%r15,%rcx), %rcx
               	movb	%cl, (%rbp,%rax)
               	movl	0x60(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x60(%rsp)
               	movl	0x60(%rsp), %eax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	addq	0x38(%rsp), %rdx
               	testl	%ebx, %ebx
               	je	<addr>
               	movq	%rdx, %rax
               	subq	%r12, %rax
               	cmpq	%rbx, %rax
               	jb	<addr>
               	movq	%rdx, %rdi
               	movq	%rbx, %rdx
               	movq	%r12, %rsi
               	callq	<addr>
               	movl	$0x0, 0x68(%rsp)
               	jmp	<addr>
               	movslq	0x68(%rsp), %rax
               	movslq	0x68(%rsp), %rcx
               	movzbq	(%r13,%rcx), %rcx
               	movb	%cl, (%r14,%rax)
               	movl	0x68(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x68(%rsp)
               	movl	0x68(%rsp), %eax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	nop
               	jmp	<addr>
               	xorl	%eax, %eax
               	leaq	-0x40(%rbx), %rcx
               	cmpq	$0x7fffffbf, %rcx       # imm = 0x7FFFFFBF
               	ja	<addr>
               	movq	%rbx, %rsi
               	andq	$-0x40, %rsi
               	leaq	(%rdx,%rsi), %rcx
               	leaq	(%r12,%rsi), %rdi
               	cmpq	%r12, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rdx, %rdi
               	setbe	%dil
               	movzbq	%dil, %rdi
               	orq	%rdi, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r12,%rax), %rcx
               	vmovups	(%rcx), %ymm0
               	vmovups	0x20(%rcx), %ymm1
               	leaq	(%rdx,%rax), %rcx
               	vmovups	%ymm0, (%rcx)
               	vmovups	%ymm1, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	vzeroupper
               	movl	%ebx, %ecx
               	andl	$0x3f, %ecx
               	movq	%rsi, %rax
               	leaq	(%rdx,%rax), %rsi
               	leaq	(%r12,%rax), %rdi
               	testl	%ecx, %ecx
               	je	<addr>
               	movzbq	%cs:(%rdi), %rdi
               	movb	%dil, %cs:(%rsi)
               	decl	%ecx
               	incq	%rax
               	leaq	(%rdx,%rax), %rsi
               	leaq	(%r12,%rax), %rdi
               	testl	%ecx, %ecx
               	jne	<addr>
               	jmp	<addr>
               	movq	%rbx, %rcx
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jbe	<addr>
               	addq	$0x1, 0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	addq	$0x1, %cs:0x38(%rsp)
               	movq	%cs:0x38(%rsp), %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	%r10, %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	xorl	%r12d, %r12d
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %r15
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rax), %rbp
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r14
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%r15, %rcx
               	subq	%r13, %rcx
               	cmpq	%rbx, %rcx
               	jb	<addr>
               	movq	%r15, %rdi
               	movq	%rbx, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	movl	$0x0, 0x48(%rsp)
               	jmp	<addr>
               	movslq	0x48(%rsp), %rax
               	movslq	0x48(%rsp), %rcx
               	movzbq	(%r14,%rcx), %rcx
               	movb	%cl, (%rbp,%rax)
               	movl	0x48(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x48(%rsp)
               	movl	0x48(%rsp), %eax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	%cs:(%r13,%rax), %rcx
               	movb	%cl, (%r15,%rax)
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	incq	%r12
               	nopl	(%rax,%rax)
               	cmpl	$0x8, %r12d
               	jl	<addr>
               	addq	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%r12d, %r12d
               	leaq	<rip>, %rbp # <addr>
               	xorl	%ebx, %ebx
               	leaq	(%rbp,%r12), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r15
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rbp,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%rbp, %rcx
               	subq	%r13, %rcx
               	cmpq	%rbx, %rcx
               	jb	<addr>
               	movq	%rbp, %rdi
               	movq	%rbx, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	movl	$0x0, 0x50(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x50(%rsp), %rcx
               	movslq	0x50(%rsp), %rdx
               	movzbq	(%r14,%rdx), %rdx
               	movb	%dl, (%rax,%rcx)
               	movl	0x50(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x50(%rsp)
               	movl	0x50(%rsp), %ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rbp,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%r13, %rcx
               	subq	%rbp, %rcx
               	cmpq	%rbx, %rcx
               	jb	<addr>
               	movq	%r13, %rdi
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	movl	$0x0, 0x58(%rsp)
               	jmp	<addr>
               	movslq	0x58(%rsp), %rcx
               	movslq	0x58(%rsp), %rdx
               	movzbq	(%rax,%rdx), %rdx
               	movb	%dl, (%r15,%rcx)
               	movl	0x58(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	(%rbp,%rax), %rcx
               	movb	%cl, (%r13,%rax)
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	movzbq	(%r13,%rax), %rcx
               	movb	%cl, (%rbp,%rax)
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	incq	%r12
               	cmpl	$0x8, %r12d
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddb	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	movq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	movq	%rax, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	addq	$0x29, %rcx
               	leaq	<rip>, %rax # <addr>
               	addq	$0x29, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	xorq	%rcx, %rax
               	movzbq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movabsq	$0x204060801020304, %rax # imm = 0x204060801020304
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x4080c100306090c, %rax # imm = 0x4080C100306090C
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x60c1218050a0f14, %rax # imm = 0x60C1218050A0F14
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x8101820070e151c, %rax # imm = 0x8101820070E151C
               	movq	%rax, <rip> # <addr>
               	movl	$0x9121b24, <rip> # imm = 0x9121B24
                                                # <addr>
               	movl	$0x9121b24, <rip> # imm = 0x9121B24
                                                # <addr>
               	movl	$0xa141e28, <rip> # imm = 0xA141E28
                                                # <addr>
               	movl	$0xa141e28, <rip> # imm = 0xA141E28
                                                # <addr>
               	movl	$0xb16212c, <rip> # imm = 0xB16212C
                                                # <addr>
               	movl	$0xb16212c, <rip> # imm = 0xB16212C
                                                # <addr>
               	movl	$0xc182430, <rip> # imm = 0xC182430
                                                # <addr>
               	movl	$0xc182430, <rip> # imm = 0xC182430
                                                # <addr>
               	movl	$0xd1a2734, <rip> # imm = 0xD1A2734
                                                # <addr>
               	movl	$0xd1a2734, <rip> # imm = 0xD1A2734
                                                # <addr>
               	movl	$0xe1c2a38, <rip> # imm = 0xE1C2A38
                                                # <addr>
               	movl	$0xe1c2a38, <rip> # imm = 0xE1C2A38
                                                # <addr>
               	movl	$0xf1e2d3c, <rip> # imm = 0xF1E2D3C
                                                # <addr>
               	movl	$0xf1e2d3c, <rip> # imm = 0xF1E2D3C
                                                # <addr>
               	movl	$0x10203040, <rip> # imm = 0x10203040
                                                # <addr>
               	movl	$0x10203040, <rip> # imm = 0x10203040
                                                # <addr>
               	vmovups	0x20(%rdi), %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vmovq	%xmm15, %rdx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrq	$0x1, %xmm15, %r8
               	vmovups	%ymm0, (%rdi)
               	vzeroupper
               	movq	<rip>, %r9 # <addr>
               	xorq	%r9, %rax
               	movq	<rip>, %r9 # <addr>
               	xorq	%r9, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%rcx, %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	vmovups	(%rsi), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vmovups	0x20(%rsi), %ymm14
               	vmovups	%ymm14, 0x20(%rdi)
               	vzeroupper
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
