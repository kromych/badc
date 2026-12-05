
split_spilled_reload_run.x64:	file format elf64-x86-64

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

<hot>:
               	subq	$0x58, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	0x20(%rdi), %rax
               	movq	(%rdi), %rcx
               	leaq	(%rax,%rcx), %r10
               	movq	%r10, 0x58(%rsp)
               	movq	0x8(%rdi), %rax
               	leaq	0x2(%rax), %rsi
               	movq	0x10(%rdi), %rax
               	leaq	0x3(%rax), %r8
               	movq	(%rdi), %r10
               	movq	%r10, 0x78(%rsp)
               	movq	%r10, %rdx
               	incq	%rdx
               	movq	0x18(%rdi), %rax
               	movq	0x78(%rsp), %r10
               	xorq	%rax, %r10
               	movq	%r10, 0x78(%rsp)
               	leaq	0x4(%rax), %r9
               	movq	0x20(%rdi), %rax
               	leaq	0x5(%rax), %r10
               	movq	0x8(%rdi), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x28(%rdi), %rax
               	movq	%rax, %r11
               	addq	0x70(%rsp), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x28(%rdi), %rax
               	movq	0x70(%rsp), %r11
               	xorq	%rax, %r11
               	movq	%r11, 0x70(%rsp)
               	leaq	0x6(%rax), %r11
               	movq	0x10(%rdi), %r15
               	movq	%r15, 0x68(%rsp)
               	movq	0x30(%rdi), %rax
               	movq	%rax, %r15
               	addq	0x68(%rsp), %r15
               	movq	%r15, 0x48(%rsp)
               	movq	0x30(%rdi), %rax
               	movq	0x68(%rsp), %r15
               	xorq	%rax, %r15
               	movq	%r15, 0x68(%rsp)
               	leaq	0x7(%rax), %r15
               	movq	%r15, 0x40(%rsp)
               	movq	0x18(%rdi), %r15
               	movq	%r15, 0x60(%rsp)
               	movq	0x38(%rdi), %rax
               	movq	%rax, %r15
               	addq	0x60(%rsp), %r15
               	movq	%r15, 0x38(%rsp)
               	movq	0x38(%rdi), %rax
               	movq	0x60(%rsp), %r15
               	xorq	%rax, %r15
               	movq	%r15, 0x60(%rsp)
               	leaq	0x8(%rax), %r15
               	movq	%r15, 0x30(%rsp)
               	xorl	%eax, %eax
               	leaq	(%rdx,%rdx,2), %rbx
               	leaq	(%rsi,%rsi,2), %r12
               	leaq	(%r8,%r8,2), %r13
               	leaq	(%r9,%r9,2), %r14
               	leaq	(%r10,%r10,2), %r15
               	leaq	(%r11,%r11,2), %rbp
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %rdi
               	xorq	%rax, %rdi
               	leaq	(%rdi,%rbx), %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%rdx, %rdi
               	subq	%rdi, %rax
               	leaq	(%rsi,%rcx), %rdi
               	xorq	%rdi, %rax
               	addq	%r12, %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%rsi, %rdi
               	subq	%rdi, %rax
               	leaq	(%r8,%rcx), %rdi
               	xorq	%rdi, %rax
               	addq	%r13, %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%r8, %rdi
               	subq	%rdi, %rax
               	leaq	(%r9,%rcx), %rdi
               	xorq	%rdi, %rax
               	addq	%r14, %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%r9, %rdi
               	subq	%rdi, %rax
               	leaq	(%r10,%rcx), %rdi
               	xorq	%rdi, %rax
               	addq	%r15, %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%r10, %rdi
               	subq	%rdi, %rax
               	leaq	(%r11,%rcx), %rdi
               	xorq	%rdi, %rax
               	addq	%rbp, %rax
               	movq	%rax, %rdi
               	shrq	$0x3, %rdi
               	xorq	%r11, %rdi
               	subq	%rdi, %rax
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x64, %ecx
               	jb	<addr>
               	xorq	%rsi, %rdx
               	xorq	%r8, %rdx
               	xorq	%r9, %rdx
               	xorq	%r10, %rdx
               	xorq	%r11, %rdx
               	xorq	0x40(%rsp), %rdx
               	xorq	0x30(%rsp), %rdx
               	xorq	0x78(%rsp), %rdx
               	xorq	0x70(%rsp), %rdx
               	xorq	0x68(%rsp), %rdx
               	xorq	0x60(%rsp), %rdx
               	xorq	0x58(%rsp), %rdx
               	xorq	0x50(%rsp), %rdx
               	xorq	0x48(%rsp), %rdx
               	xorq	0x38(%rsp), %rdx
               	xorq	%rdx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x58, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%rdi)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%rdi)
               	movl	$0x64, %esi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x29, %esi
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movl	%ecx, %edx
               	leaq	0x4(%rdx), %r8
               	xorq	%rdi, %r8
               	leaq	0xc(%r8), %rdi
               	movq	%rdi, %r8
               	shrq	$0x3, %r8
               	xorq	$0x4, %r8
               	subq	%r8, %rdi
               	leaq	0x7(%rdx), %r8
               	xorq	%r8, %rdi
               	addq	$0x15, %rdi
               	movq	%rdi, %r8
               	shrq	$0x3, %r8
               	xorq	$0x7, %r8
               	subq	%r8, %rdi
               	leaq	0xa(%rdx), %r8
               	xorq	%r8, %rdi
               	addq	$0x1e, %rdi
               	movq	%rdi, %r8
               	shrq	$0x3, %r8
               	xorq	$0xa, %r8
               	subq	%r8, %rdi
               	addq	$0xf, %rdx
               	xorq	%rdx, %rdi
               	leaq	0x2d(%rdi), %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0xf, %rdi
               	subq	%rdi, %rdx
               	movl	%ecx, %ecx
               	leaq	0x12(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x36, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x12, %rdi
               	subq	%rdi, %rdx
               	leaq	0x17(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x45, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x17, %rdi
               	subq	%rdi, %rdx
               	leaq	0x1a(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x4e, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x1a, %rdi
               	subq	%rdi, %rdx
               	leaq	0x1f(%rcx), %rdi
               	xorq	%rdi, %rdx
               	leaq	0x5d(%rdx), %rdi
               	movq	%rdi, %rdx
               	shrq	$0x3, %rdx
               	xorq	$0x1f, %rdx
               	subq	%rdx, %rdi
               	incq	%rcx
               	nopw	(%rax,%rax)
               	subl	$0x1, %esi
               	jne	<addr>
               	xorq	$0x2c, %rdi
               	xorq	%rdi, %rax
               	xorl	%ecx, %ecx
               	movl	$0x28, %esi
               	movq	%rcx, %rdx
               	movl	%ecx, %ecx
               	leaq	0x4(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0xc, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x4, %rdi
               	subq	%rdi, %rdx
               	leaq	0x7(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x15, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x7, %rdi
               	subq	%rdi, %rdx
               	leaq	0xa(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x1e, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0xa, %rdi
               	subq	%rdi, %rdx
               	leaq	0xf(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x2d, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0xf, %rdi
               	subq	%rdi, %rdx
               	leaq	0x12(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x36, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x12, %rdi
               	subq	%rdi, %rdx
               	leaq	0x17(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x45, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x17, %rdi
               	subq	%rdi, %rdx
               	leaq	0x1a(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x4e, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x1a, %rdi
               	subq	%rdi, %rdx
               	leaq	0x1f(%rcx), %rdi
               	xorq	%rdi, %rdx
               	addq	$0x5d, %rdx
               	movq	%rdx, %rdi
               	shrq	$0x3, %rdi
               	xorq	$0x1f, %rdi
               	subq	%rdi, %rdx
               	incq	%rcx
               	subl	$0x1, %esi
               	jne	<addr>
               	movq	%rdx, %rcx
               	xorq	$0x2c, %rcx
               	xorq	%rax, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	%rcx, %rax
               	andq	$0xff, %rax
               	addq	$0x48, %rsp
               	retq
