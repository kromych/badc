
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
               	testl	%edx, %edx
               	je	<addr>
               	incq	%rdi
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rax
               	movb	%al, -0x1(%rdi)
               	decq	%rdx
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
               	nopl	(%rax,%rax)
               	jmp	<addr>

<main>:
               	subq	$0x40, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r13d, %r13d
               	xorl	%r12d, %r12d
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, (%rsi,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	movb	%dl, 0x1(%rsi,%rax)
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x3(%rax), %rcx
               	movb	%cl, 0x2(%rdx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%cl, 0x2(%rsi,%rax)
               	leaq	0x4(%rax), %rcx
               	movb	%cl, 0x3(%rdx,%rax)
               	leaq	<rip>, %rdx # <addr>
               	movb	%cl, 0x3(%rdx,%rax)
               	movq	%rcx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r13), %rdi
               	leaq	(%rax,%r12), %rsi
               	movq	%rbx, %rdx
               	nop
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%r13), %rax
               	addq	%r12, %rcx
               	movl	$0x0, 0x40(%rsp)
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movslq	0x40(%rsp), %rdx
               	movslq	0x40(%rsp), %rsi
               	movzbq	(%rcx,%rsi), %rsi
               	movb	%sil, (%rax,%rdx)
               	movl	0x40(%rsp), %edx
               	incq	%rdx
               	movl	%edx, 0x40(%rsp)
               	movl	0x40(%rsp), %edx
               	cmpl	%ebx, %edx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, (%rsi,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	movb	%dl, 0x1(%rsi,%rax)
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x3(%rax), %rcx
               	movb	%cl, 0x2(%rdx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%cl, 0x2(%rsi,%rax)
               	leaq	0x4(%rax), %rcx
               	movb	%cl, 0x3(%rdx,%rax)
               	leaq	<rip>, %rdx # <addr>
               	movb	%cl, 0x3(%rdx,%rax)
               	movq	%rcx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%r13), %rax
               	addq	%r12, %rcx
               	nopw	(%rax,%rax)
               	testl	%ebx, %ebx
               	jbe	<addr>
               	movq	%rax, %rdx
               	subq	%rcx, %rdx
               	cmpq	%rbx, %rdx
               	jb	<addr>
               	movq	%rax, %rdi
               	movq	%rbx, %rdx
               	movq	%rcx, %rsi
               	nopl	(%rax)
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r13), %rdx
               	leaq	(%rax,%r12), %rsi
               	movl	$0x0, 0x48(%rsp)
               	nopl	(%rax)
               	jmp	<addr>
               	movslq	0x48(%rsp), %rax
               	movslq	0x48(%rsp), %rcx
               	movzbq	(%rsi,%rcx), %rcx
               	movb	%cl, (%rdx,%rax)
               	movl	0x48(%rsp), %eax
               	incq	%rax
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
               	movq	%rbx, %rdx
               	testl	%edx, %edx
               	jbe	<addr>
               	movzbq	(%rcx), %rsi
               	movb	%sil, (%rax)
               	incq	%rax
               	incq	%rcx
               	decq	%rdx
               	testl	%edx, %edx
               	ja	<addr>
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jbe	<addr>
               	incq	%r12
               	nop
               	cmpl	$0x8, %r12d
               	jl	<addr>
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	xorl	%r13d, %r13d
               	xorl	%r12d, %r12d
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, (%rsi,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	movb	%dl, 0x1(%rsi,%rax)
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x3(%rax), %rcx
               	movb	%cl, 0x2(%rdx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%cl, 0x2(%rsi,%rax)
               	leaq	0x4(%rax), %rcx
               	movb	%cl, 0x3(%rdx,%rax)
               	leaq	<rip>, %rdx # <addr>
               	movb	%cl, 0x3(%rdx,%rax)
               	movq	%rcx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r13), %rcx
               	leaq	(%rax,%r12), %rdx
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%rcx, %rsi
               	subq	%rdx, %rsi
               	cmpq	%rbx, %rsi
               	jb	<addr>
               	movq	%rcx, %rdi
               	movq	%rdx, %rsi
               	movq	%rbx, %rdx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%r13), %rax
               	addq	%r12, %rcx
               	movl	$0x0, 0x28(%rsp)
               	jmp	<addr>
               	movslq	0x28(%rsp), %rdx
               	movslq	0x28(%rsp), %rsi
               	movzbq	(%rcx,%rsi), %rsi
               	movb	%sil, (%rax,%rdx)
               	movl	0x28(%rsp), %edx
               	incq	%rdx
               	movl	%edx, 0x28(%rsp)
               	movl	0x28(%rsp), %edx
               	cmpl	%ebx, %edx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	nopl	(%rax)
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	(%rdx,%rax), %rsi
               	movb	%sil, (%rcx,%rax)
               	incq	%rax
               	nop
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
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	leaq	0x1(%rax), %rsi
               	movb	%sil, (%rcx,%rax)
               	movb	%sil, (%rdx,%rax)
               	leaq	0x2(%rax), %rsi
               	movb	%sil, 0x1(%rcx,%rax)
               	movb	%sil, 0x1(%rdx,%rax)
               	leaq	0x3(%rax), %rsi
               	movb	%sil, 0x2(%rcx,%rax)
               	movb	%sil, 0x2(%rdx,%rax)
               	leaq	0x4(%rax), %rsi
               	movb	%sil, 0x3(%rcx,%rax)
               	movb	%sil, 0x3(%rdx,%rax)
               	movq	%rsi, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	xorl	%r12d, %r12d
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, (%rsi,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	movb	%dl, 0x1(%rsi,%rax)
               	leaq	0x3(%rax), %rdx
               	movb	%dl, 0x2(%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, 0x2(%rsi,%rax)
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x4(%rax), %rcx
               	movb	%cl, 0x3(%rdx,%rax)
               	movb	%cl, 0x3(%rsi,%rax)
               	movq	%rcx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%r12), %rdx
               	xorl	%eax, %eax
               	nopw	(%rax,%rax)
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%rcx, %rsi
               	subq	%rdx, %rsi
               	cmpq	%rbx, %rsi
               	jb	<addr>
               	movq	%rcx, %rdi
               	movq	%rdx, %rsi
               	movq	%rbx, %rdx
               	nopl	(%rax)
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %rcx
               	movl	$0x0, 0x30(%rsp)
               	jmp	<addr>
               	movslq	0x30(%rsp), %rdx
               	movslq	0x30(%rsp), %rsi
               	movzbq	(%rcx,%rsi), %rsi
               	movb	%sil, (%rax,%rdx)
               	movl	0x30(%rsp), %edx
               	incq	%rdx
               	movl	%edx, 0x30(%rsp)
               	movl	0x30(%rsp), %edx
               	nopl	(%rax)
               	cmpl	%ebx, %edx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nop
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, (%rsi,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	movb	%dl, 0x1(%rsi,%rax)
               	leaq	0x3(%rax), %rdx
               	movb	%dl, 0x2(%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	movb	%dl, 0x2(%rsi,%rax)
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x4(%rax), %rcx
               	movb	%cl, 0x3(%rdx,%rax)
               	movb	%cl, 0x3(%rsi,%rax)
               	movq	%rcx, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%r12), %rdx
               	xorl	%eax, %eax
               	testl	%ebx, %ebx
               	jle	<addr>
               	movq	%rdx, %rsi
               	subq	%rcx, %rsi
               	nopl	(%rax)
               	cmpq	%rbx, %rsi
               	jb	<addr>
               	movq	%rdx, %rdi
               	movq	%rbx, %rdx
               	movq	%rcx, %rsi
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r12), %rcx
               	movl	$0x0, 0x38(%rsp)
               	jmp	<addr>
               	movslq	0x38(%rsp), %rdx
               	movslq	0x38(%rsp), %rsi
               	movzbq	(%rax,%rsi), %rsi
               	movb	%sil, (%rcx,%rdx)
               	movl	0x38(%rsp), %edx
               	incq	%rdx
               	movl	%edx, 0x38(%rsp)
               	movl	0x38(%rsp), %edx
               	cmpl	%ebx, %edx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	(%rcx,%rax), %rsi
               	movb	%sil, (%rdx,%rax)
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	jmp	<addr>
               	movzbq	(%rdx,%rax), %rsi
               	movb	%sil, (%rcx,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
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
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x20(%rdi), %rsi
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rdi,%rax)
               	movb	%dl, (%rcx,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x1(%rdi,%rax)
               	movb	%dl, 0x1(%rcx,%rax)
               	leaq	0x3(%rax), %rdx
               	movb	%dl, 0x2(%rdi,%rax)
               	movb	%dl, 0x2(%rcx,%rax)
               	leaq	0x4(%rax), %rdx
               	movb	%dl, 0x3(%rdi,%rax)
               	movb	%dl, 0x3(%rcx,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movl	$0x9, %edx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x9(%rax), %rcx
               	leaq	0x29(%rax), %rdx
               	leaq	<rip>, %rax # <addr>
               	addq	$0x9, %rax
               	cmpq	%rax, %rcx
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x29(%rdi), %rax
               	cmpq	%rax, %rdx
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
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
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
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
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rsi), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x20(%rsi), %xmm14
               	movups	%xmm14, 0x20(%rdi)
               	movups	0x30(%rsi), %xmm14
               	movups	%xmm14, 0x30(%rdi)
               	movl	$0x40, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
