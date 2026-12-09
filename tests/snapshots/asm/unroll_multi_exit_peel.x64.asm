
unroll_multi_exit_peel.x64:	file format elf64-x86-64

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

<scan_peeled>:
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rcx, %rax
               	negq	%rax
               	subq	%rcx, %rax
               	decq	%rax
               	retq
               	movq	%rdx, %rax
               	imulq	<rip>, %rax # <addr>
               	cmpq	%rdi, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	retq
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	%rdx, %rsi
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rax
               	cmpq	%rdi, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %ecx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	addq	%rdx, %rax
               	cmpq	%rdi, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	%rdx, %rsi
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rax
               	cmpq	%rdi, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>

<main>:
               	subq	$0x18, %rsp
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	imulq	<rip>, %rax # <addr>
               	shlq	%rax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	leaq	(%rax,%rcx), %rdx
               	movl	$0x2, %ecx
               	movq	<rip>, %rax # <addr>
               	imulq	<rip>, %rax # <addr>
               	shlq	%rax
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	cmpq	$0x10e14, %rax          # imm = 0x10E14
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x2, %rdi
               	callq	<addr>
               	cmpq	$0x870c, %rax           # imm = 0x870C
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	nop
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rsi
               	movl	$0x2, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movl	$0x3, %eax
               	movl	$0x1, %ecx
               	movq	%rcx, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	xorl	%edx, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	imulq	%rax, %rsi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rsi
               	leaq	(%rsi,%rcx), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movl	<rip>, %r10d # <addr>
               	movq	%rdx, %rcx
               	cmpl	%r10d, %edx
               	jge	<addr>
               	movq	(%rdi,%rdx,8), %rsi
               	imulq	(%r9,%rdx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, (%r8,%rdx,8)
               	jl	<addr>
               	incq	%rdx
               	nopl	(%rax,%rax)
               	cmpl	%r10d, %edx
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r10
               	movq	0x8(%rsp), %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	imulq	%rax, %rdx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	imulq	%rax, %rsi
               	leaq	(%rdx,%rsi), %rdi
               	movl	$0x2, %esi
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	imulq	%rax, %rdx
               	addq	%rdi, %rdx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rsi), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movl	<rip>, %r10d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r10d, %ecx
               	jge	<addr>
               	movq	(%rdi,%rcx,8), %rsi
               	imulq	(%r9,%rcx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rdx
               	nopw	(%rax,%rax)
               	cmpq	$0x0, (%r8,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r10d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rdx
               	addq	%rdx, %rcx
               	movq	%rcx, %r10
               	movq	0x8(%rsp), %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	imulq	%rax, %rdx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	imulq	%rax, %rsi
               	leaq	(%rdx,%rsi), %rdi
               	movl	$0x2, %esi
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	imulq	%rax, %rdx
               	addq	%rdi, %rdx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rsi), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movl	<rip>, %r10d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r10d, %ecx
               	jge	<addr>
               	movq	(%rdi,%rcx,8), %rsi
               	imulq	(%r9,%rcx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rdx
               	cmpq	$0x0, (%r8,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r10d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rdx
               	leaq	(%rdx,%rcx), %rax
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	$-0x2, %rdx
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, (%rsp)
               	movq	%rdx, %rdi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdx, (%rdi,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopl	(%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, (%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdx, (%rdi,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, (%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdx, (%rdi,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	%rdx, (%rsp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	nopl	(%rax)
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rsi
               	leaq	<rip>, %rdi # <addr>
               	nop
               	cmpq	%rdx, (%rdi,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	shlq	$0x3, %rsi
               	addq	%rsi, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	negq	%rsi
               	subq	%rcx, %rsi
               	leaq	-0x1(%rsi), %rcx
               	jmp	<addr>
               	incq	%rdx
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %edx
               	jle	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x3, %esi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x3, %esi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rsi
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	shlq	%rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
