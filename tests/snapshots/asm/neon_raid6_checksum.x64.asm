
neon_raid6_checksum.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x50, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r8d, %r8d
               	leaq	<rip>, %r9 # <addr>
               	xorl	%eax, %eax
               	movq	%r8, %rcx
               	shlq	$0x9, %rcx
               	addq	%r9, %rcx
               	imull	$0x43, %r8d, %edx
               	imull	$0xd, %eax, %esi
               	addl	%edx, %esi
               	movq	%rax, %rdi
               	sarq	$0x3, %rdi
               	imull	$0x7, %edi, %edi
               	addl	%edi, %esi
               	incl	%esi
               	andl	$0xff, %esi
               	movb	%sil, (%rcx,%rax)
               	leaq	0x1(%rax), %rsi
               	imull	$0xd, %esi, %edi
               	addl	%edx, %edi
               	sarq	$0x3, %rsi
               	imull	$0x7, %esi, %esi
               	addl	%edi, %esi
               	incl	%esi
               	andl	$0xff, %esi
               	movb	%sil, 0x1(%rcx,%rax)
               	leaq	0x2(%rax), %rsi
               	imull	$0xd, %esi, %edi
               	addl	%edx, %edi
               	sarq	$0x3, %rsi
               	imull	$0x7, %esi, %esi
               	addl	%edi, %esi
               	incl	%esi
               	andl	$0xff, %esi
               	movb	%sil, 0x2(%rcx,%rax)
               	leaq	0x3(%rax), %rsi
               	imull	$0xd, %esi, %edi
               	addl	%edx, %edi
               	sarq	$0x3, %rsi
               	imull	$0x7, %esi, %esi
               	addl	%edi, %esi
               	incl	%esi
               	andl	$0xff, %esi
               	movb	%sil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movq	%r8, %rcx
               	shlq	$0x9, %rcx
               	addq	%r9, %rcx
               	movq	%rcx, 0x28(%rsp,%r8,8)
               	incq	%r8
               	nop
               	cmpl	$0x7, %r8d
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x800(%rax), %r8
               	leaq	0x600(%rax), %r9
               	leaq	0x400(%rax), %r10
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r11
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	movzbq	(%r8,%rax), %rcx
               	movl	%ecx, %edx
               	shll	%edx
               	movl	$0x1d, %esi
               	testb	$-0x80, %cl
               	cmoveq	%rdi, %rsi
               	xorl	%esi, %edx
               	andl	$0xff, %edx
               	movzbq	(%r9,%rax), %rsi
               	xorl	%esi, %edx
               	xorl	%esi, %ecx
               	movl	%edx, %esi
               	shll	%esi
               	movl	$0x1d, %ebx
               	testb	$-0x80, %dl
               	cmoveq	%rdi, %rbx
               	xorl	%ebx, %esi
               	andl	$0xff, %esi
               	movzbq	(%r10,%rax), %rdx
               	xorl	%edx, %esi
               	xorl	%edx, %ecx
               	movl	%esi, %edx
               	shll	%edx
               	movl	$0x1d, %ebx
               	testb	$-0x80, %sil
               	cmoveq	%rdi, %rbx
               	xorl	%ebx, %edx
               	andl	$0xff, %edx
               	leaq	<rip>, %rbx # <addr>
               	movzbq	(%r11,%rax), %rsi
               	xorl	%esi, %edx
               	xorl	%esi, %ecx
               	movl	%edx, %esi
               	shll	%esi
               	movl	$0x1d, %r12d
               	xorl	%r13d, %r13d
               	testb	$-0x80, %dl
               	cmoveq	%r13, %r12
               	xorl	%r12d, %esi
               	andl	$0xff, %esi
               	movzbq	(%rbx,%rax), %rdx
               	xorl	%edx, %esi
               	xorl	%edx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	movb	%cl, (%rdx,%rax)
               	leaq	<rip>, %rcx # <addr>
               	movb	%sil, (%rcx,%rax)
               	incq	%rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movabsq	$-0x340d631b7bdddcdb, %rdx # imm = 0xCBF29CE484222325
               	movabsq	$0x100000001b3, %r8     # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsi,%rax), %rcx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x1(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x2(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%r8, %rcx
               	movzbq	0x3(%rsi,%rax), %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	imulq	%r8, %rdx
               	addq	$0x4, %rax
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rcx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rdi,%rax), %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	imulq	%rsi, %rdx
               	addq	$0x4, %rax
               	nopl	(%rax)
               	cmpl	$0x200, %eax            # imm = 0x200
               	jl	<addr>
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	testq	%rdx, %rdx
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x50, %rsp
               	retq
