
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
               	subl	%eax, %edx
               	testl	%edx, %edx
               	je	<addr>
               	incq	%rdi
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rax
               	movb	%al, -0x1(%rdi)
               	decl	%edx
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
               	subl	$0x3, %edx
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
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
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
               	nop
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
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	addq	0x38(%rsp), %rax
               	nopl	(%rax)
               	testl	%ebx, %ebx
               	jbe	<addr>
               	movq	%rax, %rcx
               	subq	%r12, %rcx
               	cmpq	%rbx, %rcx
               	jb	<addr>
               	movq	%rax, %rdi
               	movq	%rbx, %rdx
               	movq	%r12, %rsi
               	nopl	(%rax)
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
               	jmp	<addr>
               	movq	%r12, %rcx
               	movq	%rbx, %rdx
               	testl	%edx, %edx
               	jbe	<addr>
               	movzbq	(%rcx), %rsi
               	movb	%sil, (%rax)
               	incq	%rax
               	incq	%rcx
               	decl	%edx
               	testl	%edx, %edx
               	ja	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jbe	<addr>
               	addq	$0x1, 0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	nopl	(%rax)
               	cmpl	$0x8, %eax
               	jl	<addr>
               	addq	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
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
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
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
               	movzbq	(%r13,%rax), %rcx
               	movb	%cl, (%r15,%rax)
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	incq	%r12
               	cmpl	$0x8, %r12d
               	jl	<addr>
               	addq	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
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
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r15
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %rbp
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %r14
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%rcx, %rdx
               	subq	%r15, %rdx
               	cmpq	%rbx, %rdx
               	jb	<addr>
               	movq	%rcx, %rdi
               	movq	%rbx, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	movl	$0x0, 0x50(%rsp)
               	jmp	<addr>
               	movslq	0x50(%rsp), %rcx
               	movslq	0x50(%rsp), %rdx
               	movzbq	(%rbp,%rdx), %rdx
               	movb	%dl, (%rax,%rcx)
               	movl	0x50(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x50(%rsp)
               	movl	0x50(%rsp), %ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%r13, %rdx
               	subq	%rcx, %rdx
               	nopl	(%rax,%rax)
               	cmpq	%rbx, %rdx
               	jb	<addr>
               	movq	%r13, %rdi
               	movq	%rbx, %rdx
               	movq	%rcx, %rsi
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	movl	$0x0, 0x58(%rsp)
               	jmp	<addr>
               	movslq	0x58(%rsp), %rcx
               	movslq	0x58(%rsp), %rdx
               	movzbq	(%rax,%rdx), %rdx
               	movb	%dl, (%r14,%rcx)
               	movl	0x58(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	(%rcx,%rax), %rdx
               	movb	%dl, (%r13,%rax)
               	incq	%rax
               	nop
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	movzbq	(%r15,%rax), %rdx
               	movb	%dl, (%rcx,%rax)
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
               	leaq	0x20(%rcx), %r8
               	movl	$0x40, %edx
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpaddb	%ymm3, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddb	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rdi
               	movq	%r8, %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	addq	$0x9, %rax
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x20, %rcx
               	leaq	0x9(%rcx), %rdx
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x9, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x29(%rdi), %rax
               	cmpq	%rax, %rdx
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
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %rsi
               	movl	$0x9, %edx
               	callq	<addr>
               	movslq	%eax, %rax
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
               	movl	$0x1020304, <rip> # imm = 0x1020304
                                                # <addr>
               	movl	$0x1020304, <rip> # imm = 0x1020304
                                                # <addr>
               	movl	$0x2040608, <rip> # imm = 0x2040608
                                                # <addr>
               	movl	$0x2040608, <rip> # imm = 0x2040608
                                                # <addr>
               	movl	$0x306090c, <rip> # imm = 0x306090C
                                                # <addr>
               	movl	$0x306090c, <rip> # imm = 0x306090C
                                                # <addr>
               	movl	$0x4080c10, <rip> # imm = 0x4080C10
                                                # <addr>
               	movl	$0x4080c10, <rip> # imm = 0x4080C10
                                                # <addr>
               	movl	$0x50a0f14, <rip> # imm = 0x50A0F14
                                                # <addr>
               	movl	$0x50a0f14, <rip> # imm = 0x50A0F14
                                                # <addr>
               	movl	$0x60c1218, <rip> # imm = 0x60C1218
                                                # <addr>
               	movl	$0x60c1218, <rip> # imm = 0x60C1218
                                                # <addr>
               	movl	$0x70e151c, <rip> # imm = 0x70E151C
                                                # <addr>
               	movl	$0x70e151c, <rip> # imm = 0x70E151C
                                                # <addr>
               	movl	$0x8101820, <rip> # imm = 0x8101820
                                                # <addr>
               	movl	$0x8101820, <rip> # imm = 0x8101820
                                                # <addr>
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
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xf1e2d3c, <rip> # imm = 0xF1E2D3C
                                                # <addr>
               	movl	$0xf1e2d3c, <rip> # imm = 0xF1E2D3C
                                                # <addr>
               	movl	$0x10203040, <rip> # imm = 0x10203040
                                                # <addr>
               	movl	$0x10203040, <rip> # imm = 0x10203040
                                                # <addr>
               	leaq	0x20(%rdi), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x20(%rax), %rsi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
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
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	vmovups	(%rsi), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vmovups	0x20(%rsi), %ymm14
               	vmovups	%ymm14, 0x20(%rdi)
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	vzeroupper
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
