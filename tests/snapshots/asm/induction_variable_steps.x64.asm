
induction_variable_steps.x64:	file format elf64-x86-64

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

<scan>:
               	xorl	%eax, %eax
               	movl	(%rdi,%rax,4), %ecx
               	cmpl	%esi, %ecx
               	jge	<addr>
               	incq	%rax
               	movl	(%rdi,%rax,4), %ecx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	retq

<scan_down>:
               	movl	$0x3f, %eax
               	movl	(%rdi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	jle	<addr>
               	decq	%rax
               	movl	(%rdi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	jg	<addr>
               	retq

<stride>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movslq	(%rdi,%rax,4), %rdx
               	addq	%rdx, %rcx
               	addq	$0x3, %rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<stride_var>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movslq	(%rdi,%rax,4), %r8
               	addq	%r8, %rcx
               	addq	%rdx, %rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<triangle>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rdx
               	movslq	(%rdi,%rax,4), %rsi
               	addq	%rsi, %rdx
               	incq	%rcx
               	addq	%rcx, %rax
               	cmpl	$0xb, %ecx
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<upto>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movslq	(%rdi,%rax,4), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	cmpl	$0x3e, %eax
               	jle	<addr>
               	movq	%rcx, %rax
               	retq

<square_bound>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rdx
               	imulq	%rax, %rdx
               	cmpq	%rsi, %rdx
               	jge	<addr>
               	movslq	(%rdi,%rax,4), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	movq	%rax, %rdx
               	imulq	%rax, %rdx
               	cmpq	%rsi, %rdx
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<two_steps>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	movzbq	(%rdi,%rax), %r8
               	addq	%r8, %rcx
               	leaq	0x1(%rdx), %r8
               	movzbq	0x1(%rdi,%rax), %rdx
               	shlq	%rdx
               	subq	%rdx, %rcx
               	movq	%r8, %rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<down3>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	leaq	-0x1(%rsi), %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	movslq	(%rdi,%rcx,4), %rdx
               	addq	%rdx, %rax
               	subq	$0x3, %rcx
               	nopl	(%rax,%rax)
               	testl	%ecx, %ecx
               	jge	<addr>
               	retq

<last_index>:
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	movl	(%rdi,%rax,4), %ecx
               	cmpl	%edx, %ecx
               	je	<addr>
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<partition>:
               	xorl	%eax, %eax
               	movl	0xfc(%rdi), %esi
               	movq	$-0x1, %rcx
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x3f, %eax
               	jge	<addr>
               	movl	(%rdi,%rax,4), %edx
               	nopl	(%rax)
               	cmpl	%esi, %edx
               	jge	<addr>
               	leaq	0x1(%rcx), %r8
               	movl	0x4(%rdi,%rcx,4), %r9d
               	movl	%edx, 0x4(%rdi,%rcx,4)
               	movl	%r9d, (%rdi,%rax,4)
               	movq	%r8, %rcx
               	jmp	<addr>
               	leaq	0x1(%rcx), %rax
               	movslq	%eax, %rcx
               	movl	(%rdi,%rcx,4), %edx
               	movl	0xfc(%rdi), %esi
               	movl	%esi, (%rdi,%rcx,4)
               	movl	%edx, 0xfc(%rdi)
               	retq

<zigzag>:
               	xorl	%eax, %eax
               	movl	$0xa, %ecx
               	movq	%rax, %rdx
               	leaq	-0x1(%rcx), %rsi
               	leaq	0x2(%rcx), %r8
               	movl	(%rdi,%rax,4), %ecx
               	testb	$0x1, %cl
               	movq	%r8, %rcx
               	cmovneq	%rsi, %rcx
               	movslq	(%rdi,%rcx,4), %rsi
               	addq	%rsi, %rdx
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<reset>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rdx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movq	%rax, %r8
               	sarq	%r8
               	incq	%rcx
               	movl	(%rdi,%rax,4), %r9d
               	cmpl	$0x64, %r9d
               	cmovgq	%r8, %rcx
               	movslq	%ecx, %r8
               	movslq	(%rdi,%r8,4), %r8
               	addq	%r8, %rdx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	retq

<hash>:
               	movl	$0x7, %ecx
               	xorl	%eax, %eax
               	imulq	$0x1f, %rcx, %rcx
               	movzbq	(%rdi,%rax), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x5, %eax
               	jl	<addr>
               	movslq	%ecx, %rax
               	retq

<main>:
               	subq	$0x38, %rsp
               	movl	$0x100, %ecx            # imm = 0x100
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x7, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x32, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	vpmulld	%ymm2, %ymm0, %ymm4
               	vpsubd	%ymm3, %ymm4, %ymm4
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm4, (%rsi)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0xd, %rax, %rdx
               	addq	$0x5, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, (%rcx,%rax)
               	leaq	0x1(%rax), %rdx
               	imulq	$0xd, %rdx, %rdx
               	addq	$0x5, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x1(%rcx,%rax)
               	leaq	0x2(%rax), %rdx
               	imulq	$0xd, %rdx, %rdx
               	addq	$0x5, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x2(%rcx,%rax)
               	leaq	0x3(%rax), %rdx
               	imulq	$0xd, %rdx, %rdx
               	addq	$0x5, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movl	$0x40, (%rsp)
               	movl	$0x28, 0x8(%rsp)
               	movl	$0x5, 0x10(%rsp)
               	movl	$0xc8, 0x18(%rsp)
               	movl	$0xffffffd8, 0x20(%rsp) # imm = 0xFFFFFFD8
               	movq	$0x3e8, 0x28(%rsp)      # imm = 0x3E8
               	movl	0x18(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x24, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	0x20(%rsp), %edx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3f, %esi
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpq	$0xea7, %rax            # imm = 0xEA7
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	(%rsp), %esi
               	movl	0x10(%rsp), %edx
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x820, %rax            # imm = 0x820
               	je	<addr>
               	movl	$0x4, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xb, %esi
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x3de, %rax            # imm = 0x3DE
               	je	<addr>
               	movl	$0x5, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3e, %esi
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x2919, %rax           # imm = 0x2919
               	je	<addr>
               	movl	$0x6, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movq	0x28(%rsp), %rsi
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x750, %rax            # imm = 0x750
               	je	<addr>
               	movl	$0x8, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	0x8(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpq	$-0x9b8, %rax           # imm = 0xF648
               	je	<addr>
               	movl	$0x9, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	vzeroupper
               	callq	<addr>
               	cmpq	$0xea7, %rax            # imm = 0xEA7
               	je	<addr>
               	movl	$0xa, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5a, %edx
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x14, %rax
               	jne	<addr>
               	movl	(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5b, %edx
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x40, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %esi
               	vzeroupper
               	callq	<addr>
               	cmpq	$0xc410a78, %rax        # imm = 0xC410A78
               	je	<addr>
               	movl	$0xc, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	$0x100, %ecx            # imm = 0x100
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x25, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x3f, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	movl	$0x14, %r11d
               	vmovd	%r11d, %xmm4
               	vpbroadcastd	%xmm4, %ymm4
               	vpmulld	%ymm2, %ymm0, %ymm5
               	vpand	%ymm3, %ymm5, %ymm5
               	vpsubd	%ymm4, %ymm5, %ymm5
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm5, (%rsi)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x3f, %edx
               	vzeroupper
               	callq	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	xorl	%esi, %esi
               	leaq	(%rsi,%rsi,2), %rsi
               	movslq	(%rdx,%rcx,4), %rdi
               	addq	%rdi, %rsi
               	leaq	(%rsi,%rsi,2), %rsi
               	movslq	0x4(%rdx,%rcx,4), %rdi
               	addq	%rdi, %rsi
               	leaq	(%rsi,%rsi,2), %rsi
               	movslq	0x8(%rdx,%rcx,4), %rdi
               	addq	%rdi, %rsi
               	leaq	(%rsi,%rsi,2), %rsi
               	movslq	0xc(%rdx,%rcx,4), %rdi
               	addq	%rdi, %rsi
               	addq	$0x4, %rcx
               	nopl	(%rax)
               	cmpl	$0x40, %ecx
               	jl	<addr>
               	cmpl	$0x1b, %eax
               	jne	<addr>
               	movabsq	$0x2c7016b26fd4600c, %r11 # imm = 0x2C7016B26FD4600C
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	je	<addr>
               	movl	$0xd, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x28, %esi
               	vzeroupper
               	callq	<addr>
               	cmpq	$0xf28, %rax            # imm = 0xF28
               	je	<addr>
               	movl	$0xe, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	movl	(%rsp), %esi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x64, %edx
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x1289, %rax           # imm = 0x1289
               	je	<addr>
               	movl	$0xf, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
