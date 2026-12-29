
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
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	%rdx, %rsi
               	imulq	<rip>, %rsi # <addr>
               	addq	%rsi, %rax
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
               	movl	$0x1, %ecx
               	movl	$0x2, %edi
               	movl	$0x3, %r8d
               	movl	$0x4, %edx
               	movq	%rcx, <rip> # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	%r8, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	xorl	%r9d, %r9d
               	movq	<rip>, %rax # <addr>
               	imulq	<rip>, %rax # <addr>
               	shlq	%rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	cmpq	$0x10e14, %rax          # imm = 0x10E14
               	je	<addr>
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x2, %rdi
               	callq	<addr>
               	cmpq	$0x870c, %rax           # imm = 0x870C
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %edx
               	movl	$0x4, %r9d
               	leaq	<rip>, %rsi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%r9, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %r9
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%r9), %r11
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%rdi,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x4, %edx
               	leaq	<rip>, %rsi # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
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
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%rdi,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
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
               	movl	$0x4, %edx
               	leaq	<rip>, %rsi # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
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
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	imulq	(%rdi,%rax,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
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
               	movl	$0x4, %edx
               	leaq	<rip>, %rdi # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %r8 # <addr>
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
               	leaq	<rip>, %r9 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r9,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movl	$0x4, %edx
               	leaq	<rip>, %rdi # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %r8 # <addr>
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
               	leaq	<rip>, %r9 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %r11
               	movl	<rip>, %esi # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rdx
               	imulq	(%r8,%rax,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r9,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movl	$0x4, %edx
               	leaq	<rip>, %rdi # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %r8 # <addr>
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
               	movq	<rip>, %rax # <addr>
               	imulq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	<rip>, %r9 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rcx, %rdx
               	shlq	$0x3, %rax
               	leaq	(%rax,%rdx), %r11
               	movl	<rip>, %esi # <addr>
               	movq	%rcx, %rax
               	cmpl	%esi, %ecx
               	jge	<addr>
               	movq	(%rdi,%rcx,8), %rdx
               	imulq	(%r8,%rcx,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, (%r9,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movl	$0x3, %eax
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%edx, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	imulq	%rax, %rcx
               	leaq	<rip>, %r10 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rsi), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	<rip>, %edi # <addr>
               	movq	%rdx, %rcx
               	cmpl	%edi, %edx
               	jge	<addr>
               	movq	%cs:(%r8,%rdx,8), %rsi
               	imulq	(%r9,%rdx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, (%r10,%rdx,8)
               	jl	<addr>
               	incq	%rdx
               	cmpl	%edi, %edx
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r10
               	movq	0x8(%rsp), %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	movl	$0x4, %esi
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%edx, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	imulq	%rax, %rcx
               	leaq	<rip>, %r10 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rsi), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	<rip>, %edi # <addr>
               	movq	%rdx, %rcx
               	cmpl	%edi, %edx
               	jge	<addr>
               	movq	(%r8,%rdx,8), %rsi
               	imulq	(%r9,%rdx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, (%r10,%rdx,8)
               	jl	<addr>
               	incq	%rdx
               	cmpl	%edi, %edx
               	jl	<addr>
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r10
               	movq	0x8(%rsp), %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	movl	$0x4, %esi
               	leaq	<rip>, %r8 # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0x64, <rip> # <addr>
               	movq	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%edx, %edx
               	movq	<rip>, %rcx # <addr>
               	imulq	<rip>, %rcx # <addr>
               	imulq	%rax, %rcx
               	leaq	<rip>, %r10 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rsi), %r11
               	movq	%r11, 0x8(%rsp)
               	movl	<rip>, %edi # <addr>
               	movq	%rdx, %rcx
               	cmpl	%edi, %edx
               	jge	<addr>
               	movq	(%r8,%rdx,8), %rsi
               	imulq	(%r9,%rdx,8), %rsi
               	imulq	%rax, %rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, (%r10,%rdx,8)
               	jl	<addr>
               	incq	%rdx
               	cmpl	%edi, %edx
               	jl	<addr>
               	shlq	$0x3, %rcx
               	leaq	(%rcx,%rdx), %rax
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
               	callq	<addr>
               	movq	(%rsp), %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rsi
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%cs:(%rdi,%rcx,8), %rdi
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
               	movl	$0x1, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x2, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x3, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x1, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x2, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x3, %r11d
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r11, %rsi
               	jmp	<addr>
               	movl	$0x1, %esi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %esi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %esi
               	movq	<rip>, %rdi # <addr>
               	imulq	<rip>, %rdi # <addr>
               	imulq	%rax, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %r9 # <addr>
               	imulq	<rip>, %r9 # <addr>
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %rdx
               	jmp	<addr>
               	movq	<rip>, %r10 # <addr>
               	imulq	<rip>, %r10 # <addr>
               	addq	%r10, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %r9
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %r9
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	<rip>, %rdx # <addr>
               	imulq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %r9
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdi, %rdx
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	<rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r8, %rdx
               	jmp	<addr>
